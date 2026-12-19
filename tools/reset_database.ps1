# Deletes local server database state, keys, certificates and logs.
# Configuration, content, maps, mods and MySQL program files are preserved.
[CmdletBinding()]
param([switch]$Apply)

$ErrorActionPreference = 'Stop'
$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$buildRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRoot 'builds'))
$relativePaths = @('server/data', 'target/release/data')
$targets = @()

if (Get-Process mysqld,arcantia-server,arcantia-host -ErrorAction SilentlyContinue) {
    throw 'Close the server, dashboard and MySQL before resetting the database.'
}
foreach ($relative in $relativePaths) {
    $target = [IO.Path]::GetFullPath((Join-Path $buildRoot $relative))
    if (-not $target.StartsWith($buildRoot + [IO.Path]::DirectorySeparatorChar,
            [StringComparison]::OrdinalIgnoreCase)) { throw "Outside builds: $target" }
    if (-not (Test-Path -LiteralPath $target)) { continue }
    $item = Get-Item -LiteralPath $target -Force
    $ancestor = $item
    while ($ancestor -and $ancestor.FullName -ne $repositoryRoot) {
        if ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Refusing linked path: $($ancestor.FullName)"
        }
        $ancestor = $ancestor.Parent
    }
    if (Get-ChildItem -LiteralPath $target -Recurse -Force |
            Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }) {
        throw "Refusing directory containing links: $target"
    }
    $targets += $target
}
foreach ($target in $targets) {
    Write-Output "Reset local server data: $target"
    if ($Apply) { Remove-Item -LiteralPath $target -Recurse -Force }
}
if ($Apply) {
    Write-Output 'Local database state removed. Initialize the new Arcantia database next.'
} else {
    Write-Output 'Preview only. Pass -Apply to delete accounts, progress, keys, certificates and logs.'
}
