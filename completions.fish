# Let Fish match the short name as well as the group/name spelling.
function __p_projects
    command p list | while read -l name path
        printf '%s\t%s\n' "$name" "$path"
        if string match -q '*/*' -- "$name"
            printf '%s\t%s\n' (string replace -r '^.*/' '' -- "$name") "$name"
        end
    end
end
# Groups already in use, for p new GROUP/NAME and p new NAME --in GROUP.
function __p_groups
    command p list | string match -r '^[^/\t]+(?=/)' | sort -u
end
complete -c p -f
complete -c p -n 'not __fish_seen_subcommand_from add register new describe rm find list ls path scan check doctor help init skill' -a 'add register new describe rm find list path scan check doctor help init skill'
complete -c p -n 'not __fish_seen_subcommand_from add register new describe rm check doctor scan help init skill' -a '(__p_projects)'
complete -c p -n '__fish_seen_subcommand_from new' -a '(__p_groups)/' -d 'Group for the new project'
complete -c p -n '__fish_seen_subcommand_from new' -l in -rF -a '(__p_groups)' -d 'Group or parent folder'
complete -c p -n '__fish_seen_subcommand_from describe rm' -a '(command p list)'
complete -c p -n '__fish_seen_subcommand_from add register' -F
complete -c p -n '__fish_seen_subcommand_from add register new' -l desc -x -d 'Short project description'
complete -c p -n '__fish_seen_subcommand_from scan' -l dry-run
complete -c p -n '__fish_seen_subcommand_from find list ls doctor' -l json
complete -c p -n '__fish_seen_subcommand_from doctor' -l verbose -d 'Show aliases and projects without descriptions'
complete -c p -n '__fish_seen_subcommand_from init' -a 'fish zsh'
complete -c p -n '__fish_seen_subcommand_from skill; and not __fish_seen_subcommand_from install' -a install
complete -c p -n '__fish_seen_subcommand_from install' -a 'codex claude'
