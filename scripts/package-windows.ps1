#Requires -Version 7.4
# Build a portable Windows ZIP from the repository root.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows) {
    throw 'Build the portable ZIP on Windows with the MSVC toolchain and Windows SDK.'
}

$target = 'x86_64-pc-windows-msvc'
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$version = $env:GEWU_VERSION ?? ($metadata.packages | Where-Object name -eq 'gewu-gpui').version
# Link the MSVC runtime into the portable executable. Leave host build tools unchanged.
$runtime = 'target.x86_64-pc-windows-msvc.rustflags=["-Ctarget-feature=+crt-static"]'
cargo build --config $runtime --locked --release --target $target -p gewu-gpui --bin gewu-gpui

$binary = Join-Path $metadata.target_directory "$target/release/gewu-gpui.exe"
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
$archive = "$out/Gewu-windows-x86_64.zip"
Compress-Archive -LiteralPath $files -DestinationPath $archive -Force

$zip = [IO.Compression.ZipFile]::OpenRead($archive)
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
Write-Output "Built $archive"
