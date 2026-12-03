# The binary comes from EIGHTBALL_BIN or PATH; the templates from EIGHTBALL_TEMPLATES or the
# enclosing 8ball checkout (R CMD check runs from integrations/r inside the repository).
skip_if_no_8ball <- function() {
  skip_if(inherits(try(eightball:::eb_bin(), silent = TRUE), "try-error"), "8ball binary not found")
}

templates_dir <- function() {
  env <- Sys.getenv("EIGHTBALL_TEMPLATES")
  if (nzchar(env)) return(env)
  dir <- normalizePath(getwd())
  repeat {
    if (file.exists(file.path(dir, "templates", "futura-apartments.8ball.yaml"))) return(file.path(dir, "templates"))
    if (dirname(dir) == dir) return("")
    dir <- dirname(dir)
  }
}

skip_if_no_templates <- function() skip_if(!nzchar(templates_dir()), "8ball templates directory not found")
