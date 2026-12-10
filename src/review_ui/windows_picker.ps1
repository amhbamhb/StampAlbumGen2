$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$dialog = $null
$owner = $null
$exitCode = 2
try {
    Add-Type -AssemblyName System.Windows.Forms
    Add-Type -AssemblyName System.Drawing
    [System.Windows.Forms.Application]::EnableVisualStyles()

    $start = $env:STAMP_PICKER_START
    $directory = $null
    if (-not [string]::IsNullOrWhiteSpace($start)) {
        if (Test-Path -LiteralPath $start -PathType Container) {
            $directory = (Get-Item -LiteralPath $start).FullName
        } elseif (Test-Path -LiteralPath $start -PathType Leaf) {
            $directory = (Get-Item -LiteralPath $start).DirectoryName
        }
    }

    if ($env:STAMP_PICKER_KIND -eq 'folder') {
        $dialog = New-Object System.Windows.Forms.FolderBrowserDialog
        $dialog.Description = $env:STAMP_PICKER_TITLE
        $dialog.ShowNewFolderButton = $true
        if ($directory) {
            $dialog.SelectedPath = $directory
        }
    } else {
        $dialog = New-Object System.Windows.Forms.OpenFileDialog
        $dialog.Title = $env:STAMP_PICKER_TITLE
        $dialog.CheckFileExists = $true
        $dialog.Multiselect = $false
        $dialog.RestoreDirectory = $true
        if ($directory) {
            $dialog.InitialDirectory = $directory
        }
        switch ($env:STAMP_PICKER_KIND) {
            'csv' { $dialog.Filter = 'Colnect CSV (*.csv)|*.csv' }
            'stampworld' { $dialog.Filter = 'StampWorld PDF/HTML (*.pdf;*.html;*.htm)|*.pdf;*.html;*.htm' }
            'executable' {
                $dialog.Filter = 'Executables (*.exe;*.com;*.bat;*.cmd)|*.exe;*.com;*.bat;*.cmd|All files (*.*)|*.*'
                if (-not [string]::IsNullOrWhiteSpace($start) -and (Test-Path -LiteralPath $start -PathType Leaf)) {
                    $dialog.FileName = $start
                }
            }
            default { throw 'Unsupported Windows picker kind' }
        }
    }

    # Host the modal dialog on a TopMost owner Form centered on screen so Windows
    # brings the file/folder dialog in front of the browser instead of opening it
    # hidden behind other windows under CREATE_NO_WINDOW.
    $owner = New-Object System.Windows.Forms.Form
    $owner.Text = if ([string]::IsNullOrWhiteSpace($env:STAMP_PICKER_TITLE)) { 'Stamp Album Generator 2' } else { $env:STAMP_PICKER_TITLE }
    $owner.TopMost = $true
    $owner.ShowInTaskbar = $true
    $owner.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
    $owner.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterScreen
    $owner.Size = New-Object System.Drawing.Size(1, 1)
    $owner.Opacity = 0.0
    $owner.Show()
    $owner.Activate()
    $owner.BringToFront()

    if ($dialog.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) {
        $selected = if ($env:STAMP_PICKER_KIND -eq 'folder') {
            $dialog.SelectedPath
        } else {
            $dialog.FileName
        }
        [Console]::WriteLine((ConvertTo-Json -InputObject $selected -Compress))
        $exitCode = 0
    } else {
        $exitCode = 10
    }
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
} finally {
    if ($dialog) {
        $dialog.Dispose()
    }
    if ($owner) {
        $owner.Close()
        $owner.Dispose()
    }
}
exit $exitCode
