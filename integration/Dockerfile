FROM mcr.microsoft.com/playwright:v1.63.0-noble

RUN apt-get update && apt-get install -y postgresql-client \
    && rm -rf /var/lib/apt/lists/*
RUN corepack enable && corepack prepare pnpm@10 --activate

WORKDIR /work
CMD ["bash", "-c", "pnpm install --frozen-lockfile --silent && pnpm exec playwright test --trace off"]
