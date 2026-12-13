# linker_Architecture

Code structure of the Rust tool `skillmirror`, and of the Go tool it replaces. Open the file that matches the task; the labels say what each one answers.

- [Rust overview](rust_Overview.md): the five crates and the rule that dependencies point at Core, the flow of a write (settings, vault, scan, plan, apply), the rules the code keeps (hard errors, no write through links, backup before replace, per-target failure, no work on the interface thread), error and exit codes, threads, and the layers of tests and checks. Open it first, and before adding a command, a screen or a dependency.
- [Core modules](core_Modules.md): a table of every module of `Crates/Core` with its files and what it owns. Open it to find where a behaviour lives.
- [Front ends](front_Ends.md): how the command line, the interface and the HTML report use Core: command files, the shared write pipeline, the interface's state machine with job ids, screens, tests, and the report renderer. Open it before changing a command, a screen or the report.
- [Web API](web_Api.md): the JSON API of `skillmirror web`, the contract between the Rust server and the interface in `Ui/`: every read, every change, the shapes and the error answers. Open it before changing either side of the web view.
- [Go legacy](go_Legacy.md): the structure of the frozen Go tool (`cmd/`, `internal/`, `styles/`), whose sources now exist only in the history at commit `c7310f9`. Open it only to compare a behaviour with the old tool or to read the parity harness.
- [Deployment pipeline](deployment_Pipeline.md): how the binary is built on javPc and installed on g12 (`just g12 deploy`): the three steps, the CPU level and glibc limit with the reasons and the date they were read, the install path. Open it before changing the build, the target level or the install host.
