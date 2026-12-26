# The language of the start scripts: the one chosen in the console, or that of Windows.
# The texts come from app/lang, where the Traditional Chinese text is the key.
# Keep the UTF-8 mark at the start of this file: Windows PowerShell 5.1 needs it.
$script:Texts = @{}
function Set-Language([string]$Folder) {
    $file = Join-Path $Folder 'language.json'
    $code = try { (Get-Content -LiteralPath $file -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json).language } catch { $null }
    if (-not $code -or $code -eq 'auto') {
        $code = switch -Regex ((Get-UICulture).Name) {
            '^zh-(Hant|TW|HK|MO)' { 'zh-Hant'; break }
            '^zh' { 'zh-Hans'; break }
            '^ja' { 'ja'; break }
            '^de' { 'de'; break }
            default { 'en' }
        }
    }
    $app = Join-Path (Split-Path -Parent $PSScriptRoot) 'app/lang'
    # A text that is missing is shown in English.
    $script:Texts = @(foreach ($name in @($code, 'en')) {
            try { (Get-Content -LiteralPath (Join-Path $app "$name.json") -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json).text } catch { }
            if ($name -eq 'zh-Hant') { break }
        })
}
function T([string]$Key) {
    $text = $Key
    foreach ($table in $script:Texts) {
        $own = $table.PSObject.Properties[$Key]
        if ($own) { $text = $own.Value; break }
    }
    for ($i = 0; $i -lt $args.Count; $i++) { $text = $text.Replace("{$i}", [string]$args[$i]) }
    $text
}
