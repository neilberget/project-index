function p --description 'Jump to an indexed project'
    if set -q argv[1]
        switch $argv[1]
            case add register describe rm scan check doctor list ls find path help init skill '-*'
                command p $argv
                return $status
        end
    else if not status is-interactive
        command p list
        return $status
    end

    # p new prints the folder it created. It asks where on its own.
    set -l mode path
    if test "$argv[1]" = new
        set mode
    else if status is-interactive
        set mode --jump
    end
    set -l dest (command p $mode $argv)
    or return $status
    cd -- "$dest"
    or return $status
    if status is-interactive
        command p --visited "$dest"
    end
    return 0
end
