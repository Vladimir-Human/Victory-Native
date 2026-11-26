param(
    [Parameter(Mandatory)][string]$GameExecutable,
    [int]$GamePid,
    [ValidateSet('series-x','series-s')][string]$CurrentPreset = 'series-x'
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public sealed class VictoryOwner : IWin32Window {
    public IntPtr Handle { get; private set; }
    public VictoryOwner(IntPtr handle) { Handle = handle; }
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);
}
'@

$config = Join-Path (Split-Path -Parent $PSScriptRoot) 'graficos.json'
$saved = $null
if (Test-Path -LiteralPath $config -PathType Leaf) {
    try { $saved = Get-Content -LiteralPath $config -Raw | ConvertFrom-Json } catch {}
}

$form = New-Object Windows.Forms.Form
$form.Text = "Gr$([char]0xe1)ficos | Victory"
$form.FormBorderStyle = 'FixedToolWindow'
$form.ClientSize = [Drawing.Size]::new(370, 270)
$form.StartPosition = 'CenterParent'
$form.ShowInTaskbar = $false
$form.Font = [Drawing.Font]::new('Segoe UI', 10)

$tabs = New-Object Windows.Forms.TabControl
$tabs.Dock = 'Fill'
$tab = [Windows.Forms.TabPage]::new("Gr$([char]0xe1)ficos")
$tabs.TabPages.Add($tab)
$form.Controls.Add($tabs)

$label = New-Object Windows.Forms.Label
$label.Text = "Predefini$([char]0xe7)$([char]0xe3)o (sa$([char]0xed)da Full HD)"
$label.SetBounds(16, 16, 310, 24)
$tab.Controls.Add($label)

$preset = New-Object Windows.Forms.ComboBox
$preset.DropDownStyle = 'DropDownList'
$preset.SetBounds(16, 44, 320, 25)
$null = $preset.Items.Add('Series X - Equilibrado')
$null = $preset.Items.Add('Series S - Desempenho')
$nextPreset = if ($saved.preset -in 'series-x', 'series-s') { $saved.preset } else { $CurrentPreset }
$preset.SelectedIndex = [int]($nextPreset -eq 'series-s')
$tab.Controls.Add($preset)

$ray = New-Object Windows.Forms.CheckBox
$ray.Text = 'Ativar ray tracing'
$ray.Checked = $saved.ray_tracing -is [bool] -and $saved.ray_tracing
$ray.SetBounds(16, 78, 320, 26)
$tab.Controls.Add($ray)

$interiors = New-Object Windows.Forms.CheckBox
$interiors.Text = 'Clarear interiores sem ray tracing'
$interiors.Checked = $saved.brighter_interiors -is [bool] -and $saved.brighter_interiors
$interiors.Enabled = -not $ray.Checked
$interiors.SetBounds(16, 108, 320, 26)
$tab.Controls.Add($interiors)
$ray.Add_CheckedChanged({ $interiors.Enabled = -not $ray.Checked })

$status = New-Object Windows.Forms.Label
$status.Text = "As mudan$([char]0xe7)as valem na pr$([char]0xf3)xima abertura."
$status.SetBounds(16, 144, 325, 40)
$tab.Controls.Add($status)

$save = New-Object Windows.Forms.Button
$save.Text = 'Salvar'
$save.SetBounds(16, 194, 112, 32)
$save.Add_Click({
    $temp = "$config.$PID.tmp"
    try {
        $settings = @{
            preset = @('series-x', 'series-s')[$preset.SelectedIndex]
            ray_tracing = $ray.Checked
            brighter_interiors = $interiors.Checked
        }
        $settings | ConvertTo-Json | Set-Content -LiteralPath $temp -Encoding UTF8
        if (Test-Path -LiteralPath $config) {
            [IO.File]::Replace($temp, $config, "$config.bak", $true)
        } else {
            [IO.File]::Move($temp, $config)
        }
        $status.Text = "Salvo. Reinicie o Victory para aplicar."
    } catch {
        $status.Text = "Falha ao salvar. As op$([char]0xe7)$([char]0xf5)es anteriores foram mantidas."
    } finally {
        if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp }
    }
})
$tab.Controls.Add($save)

$close = New-Object Windows.Forms.Button
$close.Text = 'Voltar ao jogo'
$close.SetBounds(194, 194, 142, 32)
$close.Add_Click({ $form.Hide() })
$tab.Controls.Add($close)
$form.CancelButton = $close
$form.Add_FormClosing({
    if ($_.CloseReason -eq 'UserClosing') {
        $_.Cancel = $true
        $form.Hide()
    }
})

$state = @{ ProcessId = $GamePid; Attached = $false; Down = $false; Since = [DateTime]::UtcNow }
$timer = New-Object Windows.Forms.Timer
$timer.Interval = 100
$timer.Add_Tick({
    $game = if ($state.ProcessId) {
        Get-Process -Id $state.ProcessId -ErrorAction SilentlyContinue
    } else {
        Get-Process -Name victory -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -ieq $GameExecutable -and $_.MainWindowHandle -ne 0 } |
            Select-Object -First 1
    }
    if ($null -eq $game -or $game.Path -ine $GameExecutable -or $game.MainWindowHandle -eq 0) {
        if ($state.Attached -or ([DateTime]::UtcNow - $state.Since).TotalSeconds -gt 120) {
            $timer.Stop()
            [Windows.Forms.Application]::Exit()
        }
        return
    }
    $state.ProcessId = $game.Id
    $state.Attached = $true
    $down = [VictoryOwner]::GetAsyncKeyState(0x79) -lt 0   # F10
    $foreground = [VictoryOwner]::GetForegroundWindow()
    if ($down -and -not $state.Down) {
        if ($form.Visible -and $foreground -eq $form.Handle) {
            $form.Hide()
        } elseif ($foreground -eq $game.MainWindowHandle) {
            if (-not $form.Visible) {
                $form.Show([VictoryOwner]::new($game.MainWindowHandle))
            }
            $form.Activate()
        }
    }
    $state.Down = $down
})
$timer.Start()
[Windows.Forms.Application]::Run()
$timer.Dispose()
$form.Dispose()
