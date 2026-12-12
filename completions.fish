# Let Fish match the short name as well as the group/name spelling.
function __p_projects
    command p list | while read -l name path
        printf '%s\t%s\n' "$name" "$path"
        if string match -q '*/*' -- "$name"
            printf '%s\t%s\n' (string replace -r '^.*/' '' -- "$name") "$name"
        end
    end
end
complete -c p -f
complete -c p -n 'not __fish_seen_subcommand_from add register describe rm find list ls path scan check doctor help' -a 'add register describe rm find list path scan check doctor help'
complete -c p -n 'not __fish_seen_subcommand_from add register describe rm check doctor scan help' -a '(__p_projects)'
complete -c p -n '__fish_seen_subcommand_from describe rm' -a '(command p list)'
complete -c p -n '__fish_seen_subcommand_from add register' -F
complete -c p -n '__fish_seen_subcommand_from add register' -l desc -x -d 'Short project description'
complete -c p -n '__fish_seen_subcommand_from scan' -l dry-run
complete -c p -n '__fish_seen_subcommand_from find list ls doctor' -l json
complete -c p -n '__fish_seen_subcommand_from doctor' -l verbose -d 'Show aliases and projects without descriptions'
