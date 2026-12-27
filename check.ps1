# The same as ./check, for Windows.
param([ValidateSet("all", "rust", "page", "licences")][string]$Part = "all")
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

function Run([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program $Arguments failed" }
}
if (-not (Test-Path page/node_modules)) { Run npm @("--prefix", "page", "ci") }
if ($Part -in "all", "page") {
    foreach ($Script in "lint", "build", "test") { Run npm @("--prefix", "page", "run", $Script) }
}
if ($Part -in "all", "rust") {
    # The program takes the built page in.
    if (-not (Test-Path page/dist)) { Run npm @("--prefix", "page", "run", "build") }
    Run cargo @("fmt", "--all", "--check")
    Run cargo @("clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings")
    Run cargo @("test", "--workspace", "--locked")
    Run cargo @("run", "--locked", "--package", "compguru", "--", "--check")
}
if ($Part -in "all", "licences") { Run cargo @("deny", "--locked", "check") }
Write-Output "check: $Part passed"
