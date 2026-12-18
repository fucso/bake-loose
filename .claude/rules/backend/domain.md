---
paths: backend/src/domain/**/*.rs
---

# Domain Layer

ドメイン層はアプリケーションの最内層であり、純粋なビジネスロジックを担当する。

## 基本原則

- **依存禁止**: 外部クレート（sqlx, axum 等）、I/O操作、永続化の詳細を知らない
- **許可される依存**: Rust標準ライブラリ、serde（シリアライズのみ）、uuid（ID の NewType 用）
- **純粋関数**: 副作用を持たない純粋関数で構成

### 例外: chrono は `domain/timezone.rs` に限り許可する

日時はドメインの関心事だが Rust 標準ライブラリだけでは表現できないため、`chrono` の利用を
**`backend/src/domain/timezone.rs` のみ** に限定して許可する。

- `chrono::DateTime<FixedOffset>` / `Utc` を直接扱ってよいのは `timezone.rs` だけ
- 他のドメインモジュール（models / actions / validators）は `timezone.rs` が公開する
  `JstDateTime` を経由して日時を扱う
- `timezone.rs` は chrono を包む腐敗防止層であり、ここ以外に chrono の型が漏れないようにする

```rust
// ✅ domain/models/step.rs
use crate::domain::timezone::JstDateTime;

// ❌ domain/models/step.rs
use chrono::{DateTime, FixedOffset};
```

## ファイル配置

```
backend/src/domain/
├── models/          # Project, Trial, ...
├── actions/         # 1アクション1ファイル
│   ├── project/
│   ├── trial/
│   └── ...
├── validators/      # ドメインオブジェクト別のバリデーター
│   ├── project/
│   ├── trial/
│   └── ...
└── errors/          # ドメイン単位のエラーを一元管理
    ├── trial_error.rs
    └── ...          # 新規ドメインを追加する際は {domain}_error.rs を追加する
```

## モデル定義

```rust
// src/domain/models/project.rs

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    id: ProjectId,
    name: String,
    // ...
}

// ID は NewType パターン
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectId(pub Uuid);
```

**モデルのメソッド**:
- **ファクトリ**: `new()` - 新規作成時に使用
- **ゲッター**: フィールドへのアクセス
- **ミューテーションメソッド**: `set_xxx()`, `add_xxx()`, `remove_xxx()`, `complete()` など - 状態変更を担当
  - 内部で `updated_at` を自動更新
  - バリデーションは含まない（アクションで事前に検証）

**`from_raw()` メソッド**: リポジトリ層でのDB再構築専用。Action層やUseCase層では使用禁止。

```rust
// ✅ Repository層: from_raw() で DB から再構築
impl TrialRepository for PgTrialRepository {
    async fn find(&self, id: &TrialId) -> Option<Trial> {
        Trial::from_raw(row.id, row.name, ...)  // OK
    }
}

// ✅ Action層: ミューテーションメソッドで状態変更
pub fn execute(mut state: Trial, command: Command) -> Trial {
    state.set_name(Some(command.new_name));  // OK
    state
}

// ❌ Action層で from_raw() は使用禁止
pub fn execute(state: Trial, command: Command) -> Trial {
    Trial::from_raw(state.id(), command.new_name, ...)  // NG
}
```

**子エンティティの変更は集約ルートのメソッドを経由し、変更が記録されること**

集約が子エンティティ（`Trial` の `Step` / `Parameter` など）を持つ場合、子への変更は
**集約ルートのメソッドを通じてのみ**行い、ルートが変更履歴（`Trial::changes()`、`TrialChange`）に記録する。
リポジトリは、この履歴に記録された変更だけを DB へ反映する。記録されない変更は永続化されない。

- 集約ルートは子への `&mut` を公開しない（`steps_mut()` のようなアクセサを作らない）。
  Action は `trial.set_step_name(...)` / `trial.add_parameter(...)` など、ルートのメソッドで操作する
- 子の mutator（`Step::set_name` など）は、集約ルートのメソッドの内部、または集約に追加する前の
  新規エンティティの組み立てにだけ使う
- `from_raw()` で復元した集約の履歴は空、`new()` で作った集約は「追加」が記録された状態にする
- 履歴は記録時に正規化する（追加して削除したものは記録しない、追加済みの子への更新は記録しない、など）
- 対象の子が存在しない操作は `Result` でエラーを返し、履歴には記録しない

```rust
// ❌ 子を直接書き換える（変更が記録されず、保存されない）
state.steps_mut().iter_mut().find(|s| s.id() == &id).unwrap().set_name(name);

// ✅ ルートのメソッドを経由する（StepUpdated が記録される）
state.set_step_name(&id, name).expect("validated to exist");
```

**親子関係のある集約の構築順序**: 必ず親→子→孫の順で構築する。

```rust
// ✅ 正しい順序: Trial (親) → Step (子) → Parameter (孫)
let trial = Trial::new(project_id, name, memo);
let step = Step::new(trial.id().clone(), step_name, position);
let parameter = Parameter::new(step.id().clone(), content);
step.add_parameter(parameter);
trial.add_step(step);

// ❌ 誤った順序: 子を先に作成
let step = Step::new(trial_id, ...);  // trial_id がまだ存在しない
let trial = Trial::new(...);
```

## ドメインエラーの一元管理

**ドメインエラーはドメイン単位で `domain/errors/{domain}_error.rs` に一元管理する。**
Validator はこの domain error を直接返し、Action は `validator::func()?` の形でそのまま
伝播させる。Action 個別の `impl From<validator::Error> for Error` によるマッピングは行わない。

**なぜ一元管理するのか**: 同じドメインレイヤーで発生するエラーを Action ごとに個別の Error 型へ
都度マッピングするのは冗長であり、Action を追加するたびに同じ形の `impl From` が積み重なる。
1つのドメインに対して1つの Error 型を持たせることで、この変換コードを撤廃できる。

```rust
// src/domain/errors/trial_error.rs

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    TrialAlreadyCompleted,
    StepNotFound,
    StepAlreadyCompleted,
    ParameterNotFound,
    ParameterContentTypeMismatch,
    EmptyStepName,
    StepNameTooLong { max: usize, actual: usize },
    EmptyTrialName,
    TrialNameTooLong { max: usize, actual: usize },
    NegativeDurationValue,
    EmptyQuantityUnit,
    NonPositiveQuantityAmount,
}
```

**Validator は domain error を直接返す**（バリデーター固有の Error 型は定義しない）:

```rust
// src/domain/validators/trial/trial_status_validator.rs

use crate::domain::errors::trial_error::Error;

pub fn require_in_progress(trial: &Trial) -> Result<(), Error> {
    if trial.status() == &TrialStatus::Completed {
        return Err(Error::TrialAlreadyCompleted);
    }
    Ok(())
}
```

**Action は `pub use` で domain error を再エクスポートし、そのまま `?` で伝播させる**
（Validator が複数あっても Action 固有の Error 型は定義しない・`.map_err` によるマッピングも行わない）:

```rust
// src/domain/actions/trial/add_parameter.rs

pub use crate::domain::errors::trial_error::Error;

pub fn validate(state: &Trial, command: &Command) -> Result<(), Error> {
    trial_status_validator::require_in_progress(state)?;
    step_existence_validator::require_exists(state, &command.step_id)?;
    let step = state
        .step(&command.step_id)
        .expect("step existence already validated");
    step_status_validator::require_in_progress(step)?;
    parameter_validator::validate(&command.content)?;
    Ok(())
}
```

Validator に無い判定（例: `ParameterNotFound`）は、Action の `validate()` 内で domain error を
直接構築して返してよい:

```rust
// ✅ Validator を経由しない判定も同じ domain error を返す
let parameter = step
    .parameter(&command.parameter_id)
    .ok_or(Error::ParameterNotFound)?;
```

**Validator が実態（モデル参照）を返さない**: Validator は判定結果とエラーのみを返し（`Result<(), Error>`）、
モデルの実態が必要な場合はアクションの `validate()` 内で `state` から取得する。
Validator が実態まで返すと、Validator の責務が「条件チェック」を超えて「データ取得」まで広がってしまう。

**presentation 層でのエラー変換**: Action の Error は同じドメイン内の全 Action で共有されるため、
GraphQL エラーへの変換は Action ごとではなく **domain error の variant ごとに一度だけ** 定義する
（`impl UserFacingError for {domain}_error::Error`）。ワイルドカードアームは置かず、variant を追加したときに
変換漏れがコンパイルエラーになるようにする。各ユースケースエラーの変換は `Domain(e) => e.to_user_facing()` で
委譲し、Action 固有の言い回しで上書きしない（実例は `presentation/graphql/error/trial.rs`、`project.rs`）。

```rust
// ❌ Action ごとに変換し、残りを内部エラーへ倒す（variant 追加が検知されない）
add_step::Error::Domain(add_step_action::Error::EmptyStepName) => ...,
add_step::Error::Domain(other) => unexpected_domain_error("add_step", other),

// ✅ variant ごとに一度だけ変換し、ユースケース側は委譲する
impl UserFacingError for trial_error::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            trial_error::Error::EmptyStepName => validation_error("Step名を入力してください"),
            // ... 全 variant を列挙
        }
    }
}
add_step::Error::Domain(e) => e.to_user_facing(),
```

**テスト方針**:
- バリデーター側: 条件ごとの詳細なテスト（境界値、各パターン）
- アクション側: バリデーションが適用されることの確認（最低限）＋アクション固有の分岐

## アクション定義

validate / execute 分離パターンを採用する。`Error` は「ドメインエラーの一元管理」節の通り
`domain/errors/{domain}_error.rs` から `pub use` し、バリデーションは Validator を `?` で呼び出す:

```rust
// src/domain/actions/trial/add_step.rs

use crate::domain::validators::trial::{step_name_validator, trial_status_validator};

pub use crate::domain::errors::trial_error::Error;

pub struct Command {
    pub name: String,
    pub started_at: Option<JstDateTime>,
}

/// バリデーション
pub fn validate(state: &Trial, command: &Command) -> Result<(), Error> {
    trial_status_validator::require_in_progress(state)?;
    step_name_validator::validate(&command.name)?;
    Ok(())
}

/// 状態遷移（validate成功前提）
pub fn execute(mut state: Trial, command: Command) -> Trial {
    let position = state.steps().len() as i16;
    state.add_step(Step::new(state.id().clone(), command.name, position, command.started_at));
    state
}

/// validate + execute
pub fn run(state: Project, command: Command) -> Result<Project, Error> {
    validate(&state, &command)?;
    Ok(execute(state, command))
}
```

## アクションの責務範囲

**単一責務の原則**: 各アクションは1つの集約ルートまたは密接に関連するエンティティのみを操作する。

**集約境界の判断基準**:
- Trial と Step の関係: 独立したライフサイクルを持つ → **別アクションで管理**
- Step と Parameter の関係: Parameter は Step なしに存在できない → **同一アクションで管理可能**

```rust
// ✅ create_trial: Trial のみ作成
pub fn execute(command: Command) -> Trial {
    Trial::new(command.project_id, command.name, command.memo)
}

// ✅ add_step: Step + Parameter を作成（密接な関係）
pub fn execute(mut state: Trial, command: Command) -> Trial {
    let step = Step::new(...);
    for param in command.parameters {
        step.add_parameter(Parameter::new(...));
    }
    state.add_step(step);
    state
}

// ❌ create_trial が Step + Parameter も作成（責務過多）
pub fn execute(command: Command) -> Trial {
    let trial = Trial::new(...);
    for step_input in command.steps {
        // Step 作成ロジックが add_step と重複する
    }
    trial
}
```

**use case でのオーケストレーション**: 複数の集約操作が必要な場合は use case が複数アクションを順次呼び出す。

```rust
// use_case/trial/create_trial.rs
pub async fn execute<U: UnitOfWork>(uow: &mut U, input: Input) -> Result<Trial, Error> {
    // 1. Trial 作成（単一アクション）
    let mut trial = create_trial::run(command)?;

    // 2. Step 追加（別アクションをループ呼び出し）
    for step_command in input.steps {
        trial = add_step::run(trial, step_command)?;
    }

    // 3. 永続化
    uow.trial_repository().save(&trial).await?;
    Ok(trial)
}
```

**型の再利用**: アクションの入力型を use case で直接使用し、重複定義を避ける。

```rust
// ✅ use case が domain action の型を直接使用
pub struct Input {
    pub steps: Vec<add_step::Command>,  // domain action の型を再利用
}

// ❌ use case で同じ構造の型を重複定義
pub struct StepInput { ... }  // add_step::Command と同じ構造
```

## アンチパターン

```rust
// ❌ 外部依存
use sqlx::PgPool;
pub async fn run(pool: &PgPool, ...) { ... }

// ❌ Action層で from_raw() を使用
pub fn execute(state: Trial, command: Command) -> Trial {
    Trial::from_raw(state.id(), command.new_name, ...)  // from_raw はリポジトリ層専用
}

// ❌ ミューテーションメソッド内でバリデーション
pub fn set_name(&mut self, name: String) {
    if name.is_empty() { panic!("..."); }  // バリデーションはActionで行う
    self.name = name;
}

// ✅ Action層: ミューテーションメソッドで状態変更
pub fn execute(mut state: Project, command: Command) -> Project {
    state.set_name(command.new_name);
    state
}
```

## チェックリスト

- [ ] 外部クレートへの依存がない
- [ ] I/O操作を行っていない
- [ ] ID は NewType パターン
- [ ] 1アクション1ファイル
- [ ] validate / execute / run が分離されている
- [ ] エラー型は種類のみ（メッセージを含まない）
- [ ] `from_raw()` をAction層で使用していない（リポジトリ層専用）
- [ ] 親子関係のある集約は親→子→孫の順で構築
- [ ] 状態変更はミューテーションメソッド経由
- [ ] 子エンティティの変更は集約ルートのメソッドを経由し、変更履歴に記録されている（子への `&mut` を公開していない）
- [ ] アクションは単一責務（密接な関係のエンティティのみ同時操作）
- [ ] 他のアクションと同じロジックを重複実装していない
- [ ] ドメインモデルの状態に関わる共通バリデーションは `validators/` に切り出している
- [ ] ドメインエラーは `domain/errors/{domain}_error.rs` に一元管理されている
- [ ] Validator は `domain/errors/{domain}_error.rs` の Error を直接返している（バリデーター固有の Error 型を定義していない）
- [ ] Action は Validator の Error を `impl From` で個別マッピングせず、`pub use` での再エクスポート + `?` によるそのままの伝播になっている
