# Builds helper.dll from helper.cpp. You only need this after changing helper.cpp, because helper.dll is kept in the project.
# It needs a small C++ compiler:  winget install --id MartinStorsjo.LLVM-MinGW.UCRT --exact
$ErrorActionPreference = 'Stop'
$work = Join-Path $PSScriptRoot 'obj'
New-Item -ItemType Directory -Force $work | Out-Null

$compiler = (Get-Command 'x86_64-w64-mingw32-clang++' -ErrorAction SilentlyContinue).Source
if (-not $compiler) {
    $compiler = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\MartinStorsjo.LLVM-MinGW*" -Recurse -Filter 'x86_64-w64-mingw32-clang++.exe' |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not $compiler) { throw 'The C++ compiler is missing. The command to get it is at the top of this file.' }

# Microsoft's tool writes the C++ version of the Windows interfaces, from the ones on this PC.
if (-not (Test-Path "$work\include\winrt")) {
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest 'https://www.nuget.org/api/v2/package/Microsoft.Windows.CppWinRT/3.0.260818.1' -OutFile "$work\cppwinrt.zip" -UseBasicParsing
    Expand-Archive "$work\cppwinrt.zip" "$work\cppwinrt" -Force
    if ((Get-AuthenticodeSignature "$work\cppwinrt\bin\cppwinrt.exe").Status -ne 'Valid') { throw 'cppwinrt.exe is not signed by Microsoft.' }
    & "$work\cppwinrt\bin\cppwinrt.exe" -input local -output "$work\include"
}

Push-Location $PSScriptRoot
try {
    # The prefix map keeps the folder names of this PC out of helper.dll.
    & $compiler -std=c++20 -O2 -DUNICODE -shared -static -s "-ffile-prefix-map=$work\include=include" -I "$work\include" `
        -o helper.dll helper.cpp helper.def -lole32 -loleaut32 -lruntimeobject -luser32
    if ($LASTEXITCODE -ne 0) { throw 'helper.cpp has a problem. See above.' }
} finally { Pop-Location }
"Saved helper.dll ($([int]((Get-Item "$PSScriptRoot\helper.dll").Length / 1KB)) KB)"
