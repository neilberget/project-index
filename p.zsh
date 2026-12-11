p() {
    case "${1-}" in
        add|register|rm|scan|check|list|ls|find|path|help|-*) command p "$@"; return $? ;;
    esac
    local dest mode=path
    if [[ -o interactive ]]; then
        mode=--jump
    elif (( $# == 0 )); then
        command p list
        return $?
    fi
    dest="$(command p "$mode" "$@")" || return $?
    builtin cd -- "$dest"
}
