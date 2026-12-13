use std::process::Command;

pub fn configure_hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        command.creation_flags(0x0800_0000)
    }

    #[cfg(not(windows))]
    {
        command
    }
}
