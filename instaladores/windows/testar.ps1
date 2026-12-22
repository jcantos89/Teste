# Instala o MSI, abre o programa com dados fictícios e desinstala.
param([string]$Msi)
$ErrorActionPreference = 'Stop'

function Msiexec([string]$acao) {
    $p = Start-Process msiexec -Wait -PassThru -ArgumentList "$acao `"$Msi`" /qn /l*v instalacao.log"
    if ($p.ExitCode) { Get-Content instalacao.log -Tail 60; throw "msiexec $acao terminou com $($p.ExitCode)" }
}

$Msi = (Resolve-Path $Msi).Path
$exe = "$env:LOCALAPPDATA\Programs\Pizzaria Gestor\pizzaria-gestor.exe"
$dados = "$env:LOCALAPPDATA\PizzariaGestor"
$banco = "$dados\demonstracao\pizzaria.db"
$atalhos = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Pizzaria Gestor"

Msiexec '/i'
if (-not (Test-Path $exe)) { throw 'O programa não foi instalado.' }
if ((Get-ChildItem $atalhos -Filter *.lnk).Count -ne 2) { throw 'Faltam atalhos no menu Iniciar.' }

$p = Start-Process $exe -ArgumentList '--demo' -PassThru
foreach ($i in 1..30) { Start-Sleep 1; if (Test-Path $banco) { break } }
Start-Sleep 8
$p.Refresh()
if (-not (Test-Path $banco)) { throw 'O programa não criou os dados.' }
if ($p.HasExited -or $p.MainWindowTitle -ne 'Pizzaria Gestor') {
    throw "A janela não abriu. Título: '$($p.MainWindowTitle)', encerrou: $($p.HasExited)"
}
Stop-Process $p
$p.WaitForExit()

Msiexec '/x'
if (Test-Path $exe) { throw 'O programa continuou instalado.' }
if (Test-Path $atalhos) { throw 'Os atalhos continuaram no menu Iniciar.' }
if (-not (Test-Path $banco)) { throw 'A desinstalação apagou dados do usuário.' }
Write-Output 'O MSI instalou, abriu e desinstalou; os dados ficaram.'
