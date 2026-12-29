#Requires -Version 7.0
# Run after each interaction in a foreground JoyDeck window with the notes pane visible.
# The probe never activates a window, assigns focus, or injects keyboard or pointer events.
param(
    [Parameter(Mandatory)] [int] $OwnerProcessId,
    [Parameter(Mandatory)] [string] $ExpectedId,
    [long] $Handle = 0,
    [string] $ExpectedValue
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
if (!$Handle) { $Handle = (Get-Process -Id $OwnerProcessId).MainWindowHandle.ToInt64() }
if (!$Handle) { throw 'Provide the HWND of the JoyDeck test window.' }
$element = [System.Windows.Automation.AutomationElement]
$root = $element::FromHandle([IntPtr]$Handle)
if ($root.Current.ProcessId -ne $OwnerProcessId) { throw 'Window owner mismatch.' }
$descendants = [System.Windows.Automation.TreeScope]::Descendants
$expected = [System.Windows.Automation.PropertyCondition]::new($element::AutomationIdProperty, $ExpectedId)
$notes = [System.Windows.Automation.PropertyCondition]::new($element::AutomationIdProperty, 'speaker-notes')
$focused = [System.Windows.Automation.PropertyCondition]::new($element::HasKeyboardFocusProperty, $true)
$deadline = [DateTime]::UtcNow.AddSeconds(4)
do {
    Start-Sleep -Milliseconds 80
    # Allow the dialog animation and the platform accessibility update to complete.
    $matchesById = $root.FindAll($descendants, $expected)
    $notesNodes = $root.FindAll($descendants, $notes)
    $focusNodes = $root.FindAll($descendants, $focused)
    $actual = $element::FocusedElement
    if ($matchesById.Count -ne 1 -or $notesNodes.Count -ne 1 -or $focusNodes.Count -ne 1) { continue }
    if (!$actual -or ![System.Windows.Automation.Automation]::Compare($matchesById[0], $actual) -or
        ![System.Windows.Automation.Automation]::Compare($focusNodes[0], $actual)) { continue }
    $state = $actual.Current
    if (!$state.HasKeyboardFocus -or $state.ProcessId -ne $OwnerProcessId -or
        $state.AutomationId -ne $ExpectedId -or !$state.Name) { continue }
    $notesFocused = $notesNodes[0].Current.HasKeyboardFocus
    if ($notesFocused -ne ($ExpectedId -eq 'speaker-notes')) { continue }
    $result = [ordered]@{
        id = $state.AutomationId
        name = $state.Name
        focused = $state.HasKeyboardFocus
        notesFocused = $notesFocused
    }
    if ($PSBoundParameters.ContainsKey('ExpectedValue')) {
        $result.value = $actual.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
        if ($result.value -cne $ExpectedValue) { continue }
    }
    $result | ConvertTo-Json -Compress
    return
} while ([DateTime]::UtcNow -lt $deadline)
throw "Expected $ExpectedId. UIA focused ID '$($actual.Current.AutomationId)', matching nodes $($matchesById.Count), notes nodes $($notesNodes.Count), focused nodes $($focusNodes.Count)."
