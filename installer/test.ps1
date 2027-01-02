# Tries the installer for real: install, open, connect Claude, update, remove. Only for a PC that is thrown away
# afterwards, such as GitHub's, because it changes the settings of whoever runs it. -Short leaves out the pages and the
# exported games, for an older release that is only updated.
param([Parameter(Mandatory)][string]$Old, [Parameter(Mandatory)][string]$New, [string]$Pictures = "pictures", [switch]$Short)
$ErrorActionPreference = "Stop"
$began = Get-Date
if (-not $env:CI) { throw "This changes your own Railshot and Claude settings, so it only runs on a CI machine" }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Pictures | Out-Null
$Pictures = (Resolve-Path $Pictures).Path
$old = (Get-ChildItem "$Old\Railshot-Setup-*.exe").FullName
$app = "$env:LOCALAPPDATA\Programs\Railshot"

function Picture($name) {
    $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($s.Location, [System.Drawing.Point]::Empty, $s.Size)
    $b.Save("$Pictures\$name.png"); $g.Dispose(); $b.Dispose()
}
function Check($what, $yes) { Write-Host -NoNewline "$([int]((Get-Date) - $began).TotalSeconds) s  "; if ($yes) { Write-Host "ok   $what" } else { Picture "failed"; Get-Content "$HOME\.railshot\start.log" -ErrorAction Ignore; throw "FAILED: $what" } }
function Until($what, $seconds, [scriptblock]$is) {
    $end = (Get-Date).AddSeconds($seconds)
    while (-not (& $is)) { if ((Get-Date) -gt $end) { Check $what $false }; Start-Sleep -Milliseconds 200 }
    Check $what $true
}
function Version { (Get-ItemProperty HKCU:\Software\Railshot -ErrorAction Ignore).Version }
# The title tells our window from the ones that a program keeps to itself.
function Windows($title) { @(Get-Process Railshot*, railshot-start -ErrorAction Ignore | Sort-Object Id -Unique | Where-Object MainWindowTitle -eq $title) }
# What started the program goes first: for its first seconds it would say in a window that Railshot stopped.
function Leave { Get-Process railshot-start -ErrorAction Ignore | Stop-Process; Windows "Railshot" | Stop-Process; Start-Sleep 1 }
function Stops { @(Get-Content "$HOME\.railshot\start.log" -ErrorAction Ignore | Where-Object { $_ -match "Railshot stopped" }).Count }
function Key($process, $keys) {
    $null = (New-Object -ComObject WScript.Shell).AppActivate($process.Id)
    Start-Sleep -Milliseconds 400
    [System.Windows.Forms.SendKeys]::SendWait($keys)
}

Write-Host "--- by hand, in our own window"
$setup = Start-Process $old -PassThru
Until "the setup window opens" 60 { Windows "Railshot Setup" }
Start-Sleep 3; Picture "1-setup"
Key (Windows "Railshot Setup")[0] "{ENTER}"
Start-Sleep -Milliseconds 900; Picture "2-installing"
Until "it is installed" 60 { (Version) -and (Test-Path "$app\Uninstall.exe") }
Start-Sleep 4; Picture "3-installed"
foreach ($f in "railshot.exe", "railshot-mcp.exe", "railshot-start.exe", "examples\scenes\red-moor.json") { Check $f (Test-Path "$app\$f") }
Check "shortcuts" ((Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Railshot.lnk") -and (Test-Path "$([Environment]::GetFolderPath('Desktop'))\Railshot.lnk"))
# The older release that runs with -Short has no such notice yet.
if (-not $Short) { Check "the notice of Ajian Motion" ((Test-Path "$app\Ajian-Motion-MIT.txt") -and (Get-Content "$app\Ajian-Motion-MIT.txt" -Raw).Contains("Copyright (c)")) }
$first = Version
# The button comes when the R is full.
Until "it opens Railshot" 60 { foreach ($w in Windows "Railshot Setup") { Key $w "{ENTER}" }; Windows "Railshot" }
Until "the installer has gone" 30 { $setup.HasExited }
Until "a project with the examples" 30 { Test-Path "$HOME\Railshot\My game\.railshot\examples.json" }
Start-Sleep 3; Picture "4-start"
Leave

Write-Host "--- a project with a double click"
function Opened($folder) { @(Get-CimInstance Win32_Process -Filter "Name='railshot.exe'" | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($folder) }).Count -gt 0 }
if (-not $Short) {
    Check "the first project has its file" (Test-Path "$HOME\Railshot\My game\My game.railshot")
    $other = "$HOME\Railshot\Öther game"
    New-Item -ItemType Directory -Force "$other\scenes" | Out-Null
    '{"railshot":1,"name":"Öther game"}' | Set-Content "$other\Öther game.railshot" -Encoding utf8NoBOM
    $stops = Stops
    # As the Explorer does it: Windows finds the program by the ending.
    Start-Process "$other\Öther game.railshot"
    Until "it opens" 60 { (Opened $other) -and (Windows "Railshot") }
    Start-Sleep 5; Picture "project-1"
    # While a window is open, that one goes over to the other project.
    Start-Process "$HOME\Railshot\My game\My game.railshot"
    Until "the open window goes over to another one" 120 { (Opened "$HOME\Railshot\My game") -and -not (Opened $other) -and (Windows "Railshot") }
    Check "in one window" (@(Windows "Railshot").Count -eq 1)
    Start-Sleep 5; Picture "project-2"
    Check "the one before closed without a mistake" ((Stops) -eq $stops)
    Leave
}

Write-Host "--- every page, in one window"
foreach ($page in $(if (-not $Short) { "scene", "map", "land", "characters", "motions", "looks", "graphics", "blocks", "assets", "effects", "menus", "cutscenes", "music", "controls", "scripts", "unreal" })) {
    Start-Process "$app\railshot.exe" "--program --mute --quality low --root `"$HOME\Railshot\My game`" --open $page"
    Until "the page $page opens" 90 { Windows "Railshot" }
    Check "in one window" (@(Windows "Railshot").Count -eq 1)
    # There is no graphics card here, so getting the graphics ready takes long.
    Start-Sleep 5; $script:calm = 0
    Until "it is ready" 300 { if (@(Windows "Railshot" | Where-Object Responding).Count) { $script:calm++ } else { $script:calm = 0 }; $script:calm -gt 15 }
    Picture "page-$page"
    Leave
}

Write-Host "--- a game of its own"
$mine = "$HOME\Railshot\My game"
'{"name":"Test Gäme","maker":"Somebody","version":"1.2","start":"first-room","opens":"window","quality":"low","symbol":"moon","color":"#3355ff"}' | Set-Content "$mine\game.json" -Encoding utf8NoBOM
foreach ($form in $(if (-not $Short) { "one_file", "folder" })) {
    $g = Get-Content "$mine\game.json" -Raw | ConvertFrom-Json
    $g | Add-Member form $form -Force; $g | Add-Member program "Game $form" -Force
    $g | ConvertTo-Json | Set-Content "$mine\game.json" -Encoding utf8NoBOM
    Start-Process "$app\railshot.exe" "--export --root `"$mine`"" -Wait
    $made = "$mine\exports\Game $form"
    Check "it is made as $form" (Test-Path "$made\Game $form.exe")
    $v = (Get-Item "$made\Game $form.exe").VersionInfo
    Check "Windows knows its name and maker" ($v.FileDescription -eq "Test Gäme" -and $v.CompanyName -eq "Somebody" -and $v.FileVersion -eq "1.2")
    $i = [System.Drawing.Icon]::ExtractAssociatedIcon("$made\Game $form.exe").ToBitmap()
    $i.Save("$Pictures\icon-$form.png")
    $middle = $i.GetPixel(4, 16)
    Check "it has its own icon" ($middle.B -gt 150 -and $middle.R -lt 120)
    # Away from the engine and the project, as on the PC of a friend.
    $there = "$env:TEMP\a friend $form"
    Copy-Item $made $there -Recurse
    Start-Process "$there\Game $form.exe" "--mute" -WorkingDirectory $env:TEMP
    function Game { @(Get-Process "Game $form" -ErrorAction Ignore | Where-Object MainWindowTitle -eq "Test Gäme") }
    Until "it opens with its name" 60 { Game }
    Picture "game-$form-1"
    Start-Sleep 5; $script:calm = 0
    Until "it plays" 300 { if (@(Game | Where-Object Responding).Count) { $script:calm++ } else { $script:calm = 0 }; $script:calm -gt 15 }
    Picture "game-$form-2"
    Get-Process "Game $form" | Stop-Process
}

Write-Host "--- Claude"
$desktop = "$env:APPDATA\Claude"
New-Item -ItemType Directory -Force $desktop | Out-Null
'{"theme":"dark","mcpServers":{"other":{"command":"x"}}}' | Set-Content "$desktop\claude_desktop_config.json"
Start-Process "$app\railshot-start.exe" "--connect" -Wait
$d = Get-Content "$desktop\claude_desktop_config.json" -Raw | ConvertFrom-Json
Check "the Claude app knows Railshot, and its other settings stay" ($d.mcpServers.railshot.command -eq "$app\railshot-mcp.exe" -and $d.mcpServers.other.command -eq "x" -and $d.theme -eq "dark")
Push-Location $HOME
$said = (& claude mcp get railshot 2>&1 | Out-String); Write-Host $said
Pop-Location
Check "Claude Code knows Railshot" ($said -match "User config" -and $said.Contains("$app\railshot-mcp.exe"))

Write-Host "--- the engine, the way Claude uses it"
$i = New-Object System.Diagnostics.ProcessStartInfo "$app\railshot-mcp.exe"
$i.UseShellExecute = $false; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = $env:TEMP
$mcp = [System.Diagnostics.Process]::Start($i)
function Say($line) { $mcp.StandardInput.WriteLine($line); $mcp.StandardInput.Flush() }
Say '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}'
Check "the tools answer" ($mcp.StandardOutput.ReadLine() -match "serverInfo")
Say '{"jsonrpc":"2.0","method":"notifications/initialized"}'
Say '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"start_engine","arguments":{"scene":"first-room"}}}'
$answer = $mcp.StandardOutput.ReadLine(); Write-Host $answer.Substring(0, [Math]::Min(400, $answer.Length))
Check "an engine starts in the new project" ($answer -notmatch '"isError":true')
# A mistake in a script is an error in the log. It once ended the whole program, and only in builds for people. So not with -Short, where the older release runs here.
if (-not $Short) {
  Say '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"play","arguments":{}}}'; $null = $mcp.StandardOutput.ReadLine()
  Say '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"run_code","arguments":{"code":"after(0, function() effect(\"no-such-effect\", player.position) end)"}}}'; $null = $mcp.StandardOutput.ReadLine()
  Say '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"walk","arguments":{"seconds":0.5}}}'; $null = $mcp.StandardOutput.ReadLine()
  Say '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"read_log","arguments":{}}}'; $answer = $mcp.StandardOutput.ReadLine(); Write-Host $answer.Substring(0, [Math]::Min(700, $answer.Length))
  Check "a mistake in a script only gives an error in the log" ($answer -match "there is no effect 'no-such-effect'" -or $answer -match "there is no effect .{1,6}no-such-effect")
}

Write-Host "--- the icon in the tray, and what it opens"
Until "the icon is there" 60 { Test-Path "$HOME\.railshot\Railshot.exe" }
Start-Sleep 5
Get-Process Railshot -ErrorAction Ignore | Where-Object Path -eq "$HOME\.railshot\Railshot.exe" | Stop-Process
Start-Process "$HOME\.railshot\Railshot.exe" "--tray --of `"$app\railshot.exe`" --show"
Until "its window opens" 30 { Windows "What AI is doing" }
Start-Sleep 6; Picture "tray"

Write-Host "--- an update, while Claude still uses the old one"
$env:RAILSHOT_UPDATE_FOLDER = (Resolve-Path $New).Path
Start-Process "$app\railshot-start.exe"
Until "it finds and downloads the new version by itself" 60 { Test-Path "$HOME\.railshot\update\ready.json" }
Start-Sleep 3; Picture "5-update-ready"
Leave
Start-Process "$app\railshot-start.exe"
Until "the update window opens with the next start" 30 { Windows "Railshot Update" }
Start-Sleep -Milliseconds 1500; Picture "6-updating"
Until "the new version is in" 60 { (Version) -ne $first }
Until "Railshot opens again" 60 { (Windows "Railshot") -and -not (Windows "Railshot Update") }
Check "the tools of the running Claude were not stopped" (-not $mcp.HasExited)
Write-Host "from $first to $(Version)"
Start-Sleep 3; Picture "7-updated"
Leave

Write-Host "--- away again, with an engine and the tools still running"
Start-Process "$app\Uninstall.exe"
Until "the window of the uninstaller" 30 { Windows "Railshot Setup" }
Start-Sleep 3; Picture "8-uninstall"
Key (Windows "Railshot Setup")[0] "{ENTER}"
Until "the programs are gone" 90 { -not (Test-Path $app) }
Start-Sleep 3; Picture "9-removed"
Check "projects no longer lead to a program that is gone" (-not (Test-Path HKCU:\Software\Classes\Railshot.Project) -and -not (Test-Path HKCU:\Software\Classes\.railshot))
Check "nothing in Windows' list" (-not (Test-Path HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Railshot))
$d = Get-Content "$desktop\claude_desktop_config.json" -Raw | ConvertFrom-Json
Check "Claude has let go, and its other settings stay" (-not $d.mcpServers.railshot -and $d.mcpServers.other.command -eq "x")
Check "the person's games are still there" (Test-Path "$HOME\Railshot\My game\scenes\red-moor.json")
Get-Process "Railshot Setup" -ErrorAction Ignore | Stop-Process
Check "the tools that were running were left alone" (-not $mcp.HasExited)
$mcp.Kill()
Get-Process railshot* -ErrorAction Ignore | Stop-Process -Force

Write-Host "--- without any window, as for many PCs"
Start-Process $old "/S" -Wait
Check "installed quietly" ((Version) -eq $first)
Start-Process "$app\Uninstall.exe" "/S" -Wait
Until "removed quietly" 60 { -not (Test-Path $app) }
