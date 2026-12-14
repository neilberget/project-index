p() {
    case "${1-}" in
        add|register|describe|rm|scan|check|doctor|list|ls|find|path|help|init|skill|-*) command p "$@"; return $? ;;
    esac
    # p new prints the folder it created. It asks where on its own.
    local dest mode=path
    if [[ "${1-}" == new ]]; then
        mode=
    elif [[ -o interactive ]]; then
        mode=--jump
    elif (( $# == 0 )); then
        command p list
        return $?
    fi
    dest="$(command p $mode "$@")" || return $?
    builtin cd -- "$dest" || return $?
    if [[ -o interactive ]]; then
        command p --visited "$dest"
    fi
    return 0
}
