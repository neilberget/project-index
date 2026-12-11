function p --description 'Jump to an indexed project'
    if set -q argv[1]
        switch $argv[1]
            case add register rm scan check list ls find path help '-*'
                command p $argv
                return $status
        end
    else if not status is-interactive
        command p list
        return $status
    end

    set -l mode path
    if status is-interactive
        set mode --jump
    end
    set -l dest (command p $mode $argv)
    or return $status
    cd -- "$dest"
end
