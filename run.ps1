# The program, or with .\run.ps1 browser only the page in a browser.
param([ValidateSet("program", "browser")][string]$What = "program")
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

function Run([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program $Arguments failed" }
}
if (-not (Test-Path page/node_modules)) { Run npm @("--prefix", "page", "ci") }
if ($What -eq "program") {
    Run npm @("--prefix", "page", "run", "build")
    Run cargo @("run", "--release", "--locked", "--package", "compguru")
    exit
}
Run cargo @("build", "--release", "--locked", "--example", "serve")
if (-not $env:COMPGURU_CORE) { $env:COMPGURU_CORE = "34116" }
$core = Start-Process target/release/examples/serve.exe $env:COMPGURU_CORE -PassThru -NoNewWindow
try { npm --prefix page run dev } finally { Stop-Process $core }
