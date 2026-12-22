# Monta o MSI a partir do programa já compilado. Precisa do WiX Toolset 3.
param([string]$Programa, [string]$Versao, [string]$Saida)
$ErrorActionPreference = 'Stop'

$bin = Join-Path $env:WIX 'bin'
$objeto = Join-Path ([IO.Path]::GetTempPath()) 'pizzaria-gestor.wixobj'
New-Item -ItemType Directory -Force $Saida | Out-Null

& "$bin\candle.exe" -nologo -arch x64 "-dVersao=$Versao" "-dPrograma=$Programa" `
    "-dIcone=$PSScriptRoot\..\icone.ico" -out $objeto "$PSScriptRoot\pizzaria-gestor.wxs"
if ($LASTEXITCODE) { throw 'candle falhou' }
# ICE91 só lembra que a instalação é por usuário, o que é proposital.
& "$bin\light.exe" -nologo -ext WixUIExtension -cultures:pt-br -sice:ICE91 -spdb `
    -out "$Saida\PizzariaGestor-$Versao-x64.msi" $objeto
if ($LASTEXITCODE) { throw 'light falhou' }
