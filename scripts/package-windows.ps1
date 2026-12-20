#Requires -Version 7.4
# Check the compiled application and assemble the portable ZIP.
param(
    [Parameter(Mandatory, Position = 0)][string]$Binary,
    [Parameter(Mandatory, Position = 1)][string]$Archive
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$binary = (Resolve-Path -LiteralPath $Binary).Path
$reader = [System.Reflection.PortableExecutable.PEReader]::new([IO.File]::OpenRead($binary))
try {
    $headers = $reader.PEHeaders
    if ($headers.CoffHeader.Machine -ne 'Amd64' -or $headers.PEHeader.Subsystem -ne 'WindowsGui') {
        throw 'Expected a Windows x64 GUI executable.'
    }
    # GPUI embeds its UTF-8 manifest through a transitive native link dependency.
    $resources = $headers.PEHeader.ResourceTableDirectory
    $section = $reader.GetSectionData($resources.RelativeVirtualAddress)
    $content = [byte[]]$section.GetContent(0, $resources.Size)
    if (![Text.Encoding]::UTF8.GetString($content).Contains('PerMonitorV2')) {
        throw 'Missing per-monitor DPI awareness in the application resources.'
    }
} finally {
    $reader.Dispose()
}

$info = [Diagnostics.FileVersionInfo]::GetVersionInfo($binary)
$version = $env:GEWU_VERSION ?? $info.ProductVersion
$numeric = [version]($version.Split('-')[0] + '.0')
if ($info.ProductName -ne 'Gewu' -or $info.ProductVersion -ne $version -or $info.FileVersion -ne $version -or
    $info.ProductVersionRaw -ne $numeric -or $info.FileVersionRaw -ne $numeric) {
    throw "Expected Gewu $version in the executable's version resource."
}
# A negative ID selects the native resource by number, as GPUI does when opening a window.
$icon = [Drawing.Icon]::ExtractIcon($binary, -1, 32)
if (!$icon) {
    throw 'Missing application icon at resource ID 1.'
}
$icon.Dispose()

$out = New-Item -ItemType Directory -Force -Path 'build/windows'
Copy-Item -LiteralPath $binary -Destination "$out/Gewu.exe"
Get-Content -Path LICENSE, assets/licenses/*.txt | Set-Content -LiteralPath "$out/LICENSE"
$files = @("$out/Gewu.exe", "$out/LICENSE")
Compress-Archive -LiteralPath $files -DestinationPath $Archive -Force

$zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Archive).Path)
try {
    if ($zip.Entries.Count -ne $files.Count) {
        throw 'Unexpected files in the portable ZIP.'
    }
    foreach ($file in $files) {
        $entry = $zip.GetEntry([IO.Path]::GetFileName($file))
        $stream = $entry.Open()
        try {
            if ((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath $file).Hash) {
                throw "Corrupt archive entry for $file."
            }
        } finally {
            $stream.Dispose()
        }
    }
} finally {
    $zip.Dispose()
}
Write-Output "Built $Archive"
