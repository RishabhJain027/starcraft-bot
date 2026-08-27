# Build script for StarCraft Brood War Bot (32-bit Win32 BWAPI module)
$ErrorActionPreference = "Stop"

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $scriptDir

$llvmMinGW = "C:\Users\Asus\AppData\Local\Microsoft\WinGet\Packages\MartinStorsjo.LLVM-MinGW.MSVCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\llvm-mingw-20260616-msvcrt-x86_64\bin"
if (Test-Path $llvmMinGW) {
    $env:Path = "$llvmMinGW;$env:USERPROFILE\.cargo\bin;$env:Path"
} else {
    $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
}

Write-Host "==> Building starcraft-bot in release mode for i686-pc-windows-gnu..." -ForegroundColor Cyan
cargo build --package starcraft-bot --release --target i686-pc-windows-gnu

$distDir = Join-Path $scriptDir "dist"
New-Item -ItemType Directory -Force -Path $distDir | Out-Null
$bwapiDataDir = Join-Path $distDir "bwapi-data"
New-Item -ItemType Directory -Force -Path $bwapiDataDir | Out-Null

Copy-Item "target\i686-pc-windows-gnu\release\starcraft_bot.dll" (Join-Path $bwapiDataDir "StarCraftBot.dll") -Force
Copy-Item "target\i686-pc-windows-gnu\release\starcraft_bot.dll" (Join-Path $bwapiDataDir "Dll.dll") -Force
Copy-Item "bwapi-sys\lib\BWAPIC.dll" (Join-Path $bwapiDataDir "BWAPIC.dll") -Force
Copy-Item "bwapi-sys\lib\BWAPI.dll" (Join-Path $bwapiDataDir "BWAPI.dll") -Force

Write-Host "==> Build complete! Output packaged in dist/bwapi-data/" -ForegroundColor Green
Write-Host "Files in dist/bwapi-data:"
Get-ChildItem $bwapiDataDir | Select-Object Name, Length
