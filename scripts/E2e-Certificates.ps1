#Requires -Version 7.2
using namespace System.Security.Cryptography
using namespace System.Security.Cryptography.X509Certificates

function New-NaVyletTestRequest {
    param([string]$Name, [RSA]$Key, [bool]$Issuer)
    $request = [CertificateRequest]::new("CN=$Name", $Key, [HashAlgorithmName]::SHA256, [RSASignaturePadding]::Pkcs1)
    $request.CertificateExtensions.Add([X509BasicConstraintsExtension]::new($Issuer, $Issuer, 0, $true))
    $usage = if ($Issuer) { [X509KeyUsageFlags]::KeyCertSign } else { [X509KeyUsageFlags]::DigitalSignature }
    $request.CertificateExtensions.Add([X509KeyUsageExtension]::new($usage, $true))
    $request.CertificateExtensions.Add([X509SubjectKeyIdentifierExtension]::new($request.PublicKey, $false))
    return $request
}

function Initialize-NaVyletTestCertificates {
    # Local Windows test lane only. No keys are imported into any system trust store.
    if (!$IsWindows) { throw 'Встроенное хранение тестового пароля использует Windows DPAPI.' }
    $dir = [IO.Path]::GetFullPath("$PSScriptRoot/../.local/android-home/keys")
    [IO.Directory]::CreateDirectory($dir) | Out-Null
    $result = [PSCustomObject]@{
        Application = "$dir/e2e-app.p12"
        Server = "$dir/e2e-https.p12"
        Ca = "$dir/e2e-ca.pem"
        Pin = "$dir/e2e-app.sha256"
        Password = "$dir/e2e.dpapi"
    }
    $count = @($result.PSObject.Properties.Value | Where-Object { Test-Path -LiteralPath $_ }).Count
    if ($count -eq 5) { return $result }
    if ($count -ne 0) { throw "Неполный набор E2E. Восстановите исходные файлы в $dir. Ключ не перезаписан." }
    $pass = [Convert]::ToHexString([RandomNumberGenerator]::GetBytes(24))
    $from = [DateTimeOffset]::UtcNow.AddDays(-1)
    $keys = @([RSA]::Create(3072), [RSA]::Create(3072), [RSA]::Create(3072))
    try {
        $apk = (New-NaVyletTestRequest 'NaVylet E2E Test Only' $keys[0] $false).CreateSelfSigned($from, $from.AddYears(10))
        $issuer = (New-NaVyletTestRequest 'NaVylet Local Test CA' $keys[1] $true).CreateSelfSigned($from, $from.AddYears(5))
        $request = New-NaVyletTestRequest 'localhost' $keys[2] $false
        $san = [SubjectAlternativeNameBuilder]::new()
        $san.AddDnsName('localhost')
        $san.AddIpAddress([Net.IPAddress]::Loopback)
        $request.CertificateExtensions.Add($san.Build())
        $usage = [OidCollection]::new()
        $usage.Add([Oid]::new('1.3.6.1.5.5.7.3.1')) | Out-Null
        $request.CertificateExtensions.Add([X509EnhancedKeyUsageExtension]::new($usage, $false))
        $cert = $request.Create($issuer, $from.AddMinutes(1), $from.AddYears(4), [RandomNumberGenerator]::GetBytes(16))
        $server = [RSACertificateExtensions]::CopyWithPrivateKey($cert, $keys[2])
        $chain = [X509Certificate2Collection]::new()
        $chain.Add($server) | Out-Null
        # The CA private key is never exported.
        $publicIssuer = [X509Certificate2]::CreateFromPem($issuer.ExportCertificatePem())
        $chain.Add($publicIssuer) | Out-Null
        $pass | ConvertTo-SecureString -AsPlainText -Force | ConvertFrom-SecureString | Set-Content -LiteralPath $result.Password
        [IO.File]::WriteAllBytes($result.Application, $apk.Export([X509ContentType]::Pkcs12, $pass))
        [IO.File]::WriteAllBytes($result.Server, $chain.Export([X509ContentType]::Pkcs12, $pass))
        [IO.File]::WriteAllText($result.Ca, $issuer.ExportCertificatePem())
        [IO.File]::WriteAllText($result.Pin, $apk.GetCertHashString([HashAlgorithmName]::SHA256).ToLowerInvariant())
    } finally {
        foreach ($item in @($apk, $issuer, $cert, $server, $publicIssuer) + $keys) {
            if ($null -ne $item) { $item.Dispose() }
        }
    }
    return $result
}

function Invoke-NaVyletWithTestPassword {
    param([string]$Path, [scriptblock]$Action)
    $secure = Get-Content -LiteralPath $Path | ConvertTo-SecureString
    $old = $env:NAVYLET_TEST_PASSWORD
    try {
        $env:NAVYLET_TEST_PASSWORD = [Net.NetworkCredential]::new('', $secure).Password
        & $Action
    } finally {
        $env:NAVYLET_TEST_PASSWORD = $old
        $secure.Dispose()
    }
}
