# Read a local log or a log from a host with a ,ssh-<host> wrapper.
def main [
    log: path # Log filename
    host: string = "local" # Host name, or local
]: nothing -> nothing {
    if $host == "local" {
        let state = (if $env.XDG_STATE_HOME? == null { $env.HOME | path join ".local" "state" } else { $env.XDG_STATE_HOME })
        ^jq . ($state | path join "agent-tool-check" $log)
    } else {
        let command = $",ssh-($host)"
        let filename = ($log | to nuon)
        let remote = (r#'let state = (if $env.XDG_STATE_HOME? == null { $env.HOME | path join ".local" "state" } else { $env.XDG_STATE_HOME }); ^jq . ($state | path join "agent-tool-check" __LOG__)'# | str replace '__LOG__' $filename)
        ^$command --command $remote
    }
}
