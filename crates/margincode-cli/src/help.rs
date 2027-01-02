//! `av --help`: the commands in groups, because clap lists every subcommand under one heading.

use clap::Command;

/// Every command with what it is for in a few words; `av COMMAND --help` has the rest.
const GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "Start here",
        &[
            ("init", "Connect this project and your agents to its memory"),
            ("doctor", "Check that your agents get this project's notes"),
            ("up", "Start av on this computer"),
            ("down", "Stop it"),
            ("uninstall", "Take out what `av init` added"),
        ],
    ),
    (
        "Memory",
        &[
            ("context", "What an agent is given when it starts"),
            ("search", "Search the notes for words"),
            ("record", "Write down a decision, a dead end or a note"),
            ("expand", "The full text behind an id you were shown"),
            ("why", "Why a line of code is the way it is"),
            ("remove", "Remove a note for good"),
            (
                "checks",
                "Have your own agent check new notes against the code",
            ),
            (
                "constitution",
                "The rules every agent gets (also `av rule`)",
            ),
            ("convention", "Rules for some of the files"),
            (
                "check-rules",
                "Find what CLAUDE.md or AGENTS.md gets wrong about the code",
            ),
            (
                "pr-check",
                "What the notes say about the files a change touches",
            ),
            ("export", "Write all notes to a file"),
            ("import", "Read them back in, or from another memory tool"),
        ],
    ),
    (
        "Questions for you",
        &[
            ("attention", "What needs a person or an agent now"),
            ("ask", "Ask a person instead of guessing"),
            ("answer", "Answer a question an agent asked"),
            ("held", "Notes that wait for a person's yes"),
            ("hold", "Hold a note back from agents"),
            ("release", "Let agents see a held note"),
        ],
    ),
    (
        "A server for several computers",
        &[
            ("login", "Sign in to a server"),
            ("logout", "Sign out"),
            ("start", "Connect with the one line from the board"),
            ("send", "Send this project's commits to its server"),
            ("pull", "Get what was merged there"),
        ],
    ),
    (
        "Tasks: several agents at once, each in its own copy (optional)",
        &[
            ("task", "Start, list and describe tasks"),
            ("status", "Where a task stands"),
            ("checkpoint", "Save the task's work so far"),
            ("submit", "Hand the task to review"),
            ("validate", "Run a check and keep its result"),
            ("review", "Approve, or ask for changes"),
            ("merge", "Merge an approved task into main"),
            ("sync", "Bring main's changes into the task"),
            ("undo", "Take back the newest merge"),
            ("revert", "Undo an older merge with a new commit"),
            ("abandon", "End a task for good"),
            ("handoff", "Give the task to another agent"),
            ("claim", "Take over a task"),
            ("bundle", "What the next agent or reviewer needs to know"),
            ("notes", "A task's notes, for its pull request"),
            ("widen", "Get files the task's copy leaves out"),
            ("remote", "A task's files on another computer"),
            ("post", "Add a task to the list"),
            ("backlog", "The tasks that wait"),
            ("next", "Take the next task that fits"),
            ("watch", "Do tasks as they are added, with your own agent"),
            ("agent", "What each agent is good at and costs"),
            ("target", "A goal that tasks count toward"),
        ],
    ),
    (
        "Main's history and health",
        &[
            ("log", "Main's history"),
            ("show", "A file at a commit"),
            ("diff", "What changed between two commits"),
            ("runner", "Run the project's check after each merge"),
            ("health", "Whether main passes its check"),
            ("bisect", "Find the merge that broke main"),
        ],
    ),
    (
        "Upkeep, and for scripts",
        &[
            ("repo", "Add a project and change its settings"),
            ("dream", "Have an agent check old notes against the code"),
            ("verdict", "What those checks found"),
            ("receipt", "What was sent to an agent, and why"),
            ("events", "The feed of what happened to tasks"),
            ("disk", "What av uses on disk"),
            ("gc", "Free the space of finished tasks"),
            ("reindex", "Rebuild the search by meaning"),
            ("hook", "What agents' hooks call"),
        ],
    ),
];

pub fn grouped(cmd: Command) -> Command {
    let width = GROUPS
        .iter()
        .flat_map(|(_, commands)| *commands)
        .map(|(name, _)| name.len())
        .max()
        .unwrap_or(0);
    let mut list = String::new();
    for (heading, commands) in GROUPS {
        list += &format!("{heading}:\n");
        for (name, what) in *commands {
            list += &format!("  {name:width$}  {what}\n");
        }
        list.push('\n');
    }
    list += "`av COMMAND --help` says more about one command.";
    cmd.before_help(list).help_template(
        "{about-with-newline}\n{usage-heading} {usage}\n\n{before-help}Options:\n{options}{after-help}",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn every_command_is_in_the_help_once() {
        let mut listed: Vec<&str> = GROUPS
            .iter()
            .flat_map(|(_, commands)| commands.iter().map(|(name, _)| *name))
            .collect();
        listed.sort_unstable();
        let cli = crate::Cli::command();
        let mut known: Vec<&str> = cli
            .get_subcommands()
            .filter(|c| !c.is_hide_set())
            .map(Command::get_name)
            .collect();
        known.sort_unstable();
        assert_eq!(listed, known, "a new command needs a line in GROUPS");
    }

    #[test]
    fn a_line_of_the_list_fits_a_terminal() {
        let help = grouped(crate::Cli::command()).render_help().to_string();
        let list = help.split("Options:").next().unwrap();
        for line in list.lines() {
            assert!(line.chars().count() <= 80, "{line}");
        }
    }
}
