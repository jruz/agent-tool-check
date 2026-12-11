set working-directory := '..'

state-directory := env('XDG_STATE_HOME', env('HOME') / '.local/state')
log-directory := state-directory / 'agent-tool-check'

errors-read HOST='local':
    nu scripts/logs-read.nu errors.log {{ quote(HOST) }}

errors-clear:
    truncate --size 0 {{ quote(log-directory / 'errors.log') }}

denials-read HOST='local':
    nu scripts/logs-read.nu denial.log {{ quote(HOST) }}

denials-clear:
    truncate --size 0 {{ quote(log-directory / 'denial.log') }}
