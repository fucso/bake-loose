terraform {
  required_version = "1.17.3"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "= 8.12.0"
    }
    google-beta = {
      source  = "hashicorp/google-beta"
      version = "= 8.12.0"
    }
    cloudflare = {
      source  = "cloudflare/cloudflare"
      version = "= 5.30.0"
    }
    # ベータ版は版を正確に指定しないとインストールされない
    neon = {
      source  = "neondatabase/neon"
      version = "= 0.19.0-beta.5"
    }
  }

  # bucket と endpoints は backend.hcl で渡す。skip_* は R2 が AWS の API を持たないため
  backend "s3" {
    key                         = "bake-loose/terraform.tfstate"
    region                      = "auto"
    use_lockfile                = true
    use_path_style              = true
    skip_credentials_validation = true
    skip_region_validation      = true
    skip_requesting_account_id  = true
    skip_metadata_api_check     = true
    skip_s3_checksum            = true
  }
}
