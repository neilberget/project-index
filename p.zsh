p() {
    case "${1-}" in
        add|register|describe|rm|scan|check|doctor|list|ls|find|path|help|-*) command p "$@"; return $? ;;
    esac
    local dest mode=path
    if [[ -o interactive ]]; then
        mode=--jump
    elif (( $# == 0 )); then
        command p list
        return $?
    fi
    dest="$(command p "$mode" "$@")" || return $?
    builtin cd -- "$dest" || return $?
    if [[ -o interactive ]]; then
        command p --visited "$dest"
    fi
    return 0
}
