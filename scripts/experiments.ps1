#Requires -Version 7.0
param([string] $BaseUrl = 'http://127.0.0.1:3000')
$ErrorActionPreference = 'Stop'

$cases = @(
    @{ scenario = 'normal' }
    @{ scenario = 'exact' }
    @{ scenario = 'over-demand'; requests = 100 }
    @{ scenario = 'over-demand'; requests = 1000 }
    @{ scenario = 'last-seat' }
    @{ scenario = 'duplicate' }
    @{ scenario = 'same-workshop' }
    @{ scenario = 'overlap' }
    @{ scenario = 'adjacent' }
    @{ scenario = 'idempotent' }
)

$results = foreach ($case in $cases) {
    $json = $case | ConvertTo-Json -Compress
    $report = Invoke-RestMethod -Uri "$($BaseUrl.TrimEnd('/'))/api/lab/run" -Method Post -ContentType 'application/json' -Body $json
    if ($report.protected.violations.Count -ne 0) {
        throw "El ensayo $($case.scenario) detectó violaciones en SafeEnroll."
    }
    $report
}
ConvertTo-Json -InputObject @($results) -Depth 8
