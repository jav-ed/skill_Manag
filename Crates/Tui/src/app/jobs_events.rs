//! What happens when a background job reports.

use std::sync::Arc;

use super::{App, Screen};
use crate::event::{Job, JobId};
use crate::items::Mode;
use crate::jobs;
use crate::jobs::install::{self, Placed};
use crate::preview::Preview;
use crate::results::Kind;
use crate::screens::{History, HistoryPhase, LocalPhase, Pending, Phase, Purpose, Work};

impl App {
    /// A report counts only while the screen still waits for that job. Anything else is the late word of
    /// a job the user has left behind, and it must not write into whatever page is open now.
    pub(super) fn on_job(&mut self, id: JobId, job: Job) {
        match job {
            Job::Loaded(result) if self.loading == Some(id) => self.on_loaded(*result),
            Job::Checked(result) if self.checking == Some(id) => {
                self.checking = None;
                if let Screen::Setup(setup) = &mut self.screen {
                    setup.checked(*result);
                }
            }
            Job::Placed(result) if self.checking == Some(id) => {
                self.checking = None;
                match *result {
                    Ok(placed) => self.on_placed(placed),
                    Err(message) => {
                        if let Screen::Place(place) = &mut self.screen {
                            place.refused(message);
                        }
                    }
                }
            }
            Job::Located(result) if self.comparing == Some(id) => self.on_located(*result),
            Job::PromotePlanned(result) if self.running == Some(id) => {
                self.on_promote_planned(*result);
            }
            Job::Promoted(done) if self.running == Some(id) => self.on_promoted(*done),
            Job::Planned(pending) if self.running == Some(id) => self.on_planned(*pending),
            Job::Diffed(page) if self.running == Some(id) => {
                self.running = None;
                if let Some(work) = self.work_mut() {
                    work.phase = Phase::Diff(page);
                }
            }
            Job::Runs(result) if self.listing == Some(id) => {
                self.listing = None;
                if let Some(history) = self.history_mut() {
                    match *result {
                        Ok(runs) => history.loaded(runs),
                        Err(message) => history.phase = HistoryPhase::Failed(message),
                    }
                }
            }
            Job::UndoPlanned(result) if self.running == Some(id) => {
                if let Some(history) = self.history_mut() {
                    history.phase = match *result {
                        // Nothing that could be put right: the page says why, and there is nothing to ask.
                        Ok(view) if view.actionable() == 0 => HistoryPhase::Done(Box::new(view)),
                        Ok(view) => HistoryPhase::Confirm(Box::new(view)),
                        Err(message) => HistoryPhase::Failed(message),
                    };
                }
            }
            Job::Undone(result) if self.running == Some(id) => {
                self.job_ended();
                if let Some(history) = self.history_mut() {
                    history.scroll = 0;
                    history.phase = match *result {
                        Ok(view) => HistoryPhase::Done(Box::new(view)),
                        Err(message) => HistoryPhase::Failed(message),
                    };
                }
            }
            Job::Progress { done, total } if self.running == Some(id) => {
                if let Some(work) = self.work_mut()
                    && let Phase::Running { kind, .. } = work.phase
                {
                    work.phase = Phase::Running { kind, done, total };
                }
                if let Some(history) = self.history_mut()
                    && matches!(history.phase, HistoryPhase::Running { .. })
                {
                    history.phase = HistoryPhase::Running { done, total };
                }
                self.local_progress(done, total);
            }
            Job::Finished(results) if self.running == Some(id) => {
                self.job_ended();
                if let Some(work) = self.work_mut() {
                    work.scroll = 0;
                    work.phase = Phase::Done(results);
                }
            }
            Job::Failed(message) if self.running == Some(id) => {
                self.job_ended();
                if let Some(work) = self.work_mut() {
                    work.phase = Phase::Failed(message);
                } else if let Some(history) = self.history_mut() {
                    history.phase = HistoryPhase::Failed(message);
                } else if let Some(local) = self.local_mut() {
                    local.phase = LocalPhase::Failed(message);
                }
            }
            _ => {}
        }
    }

    /// The disk changed or the job failed, so the scan is stale and the next page needs a new one.
    pub(super) fn job_ended(&mut self) {
        self.running = None;
        self.quit_warned = false;
        self.session = None;
    }

    fn on_loaded(&mut self, result: Result<crate::session::Session, String>) {
        self.loading = None;
        match result {
            Ok(session) => {
                let session = Arc::new(session);
                self.session = Some(Arc::clone(&session));
                if let Some(work) = self.work_mut()
                    && matches!(work.phase, Phase::Loading)
                {
                    work.populate(&session);
                }
            }
            Err(message) => {
                if let Some(work) = self.work_mut()
                    && matches!(work.phase, Phase::Loading)
                {
                    work.phase = Phase::Failed(message);
                }
            }
        }
    }

    /// Starts working out what the selection would do. Nothing is written until the user has seen it.
    pub(super) fn plan(&mut self, pending: Pending) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let id = self.new_job();
        self.running = Some(id);
        if let Some(work) = self.work_mut() {
            work.phase = Phase::Planning(pending.kind);
        }
        jobs::spawn_plan(self.tx.clone(), id, session, pending);
    }

    /// Starts reading the files that the plan of the question would change.
    pub(super) fn diff(&mut self, pending: Pending) {
        let id = self.new_job();
        self.running = Some(id);
        jobs::spawn_diff(self.tx.clone(), id, pending);
    }

    /// Starts working out and reading what the skill under the cursor would change.
    pub(super) fn peek(&mut self, pending: Pending) {
        let Some(session) = self.session.clone() else {
            if let Some(work) = self.work_mut() {
                work.phase =
                    Phase::Failed("internal error: no scan to look at the changes in".to_string());
            }
            return;
        };
        let id = self.new_job();
        self.running = Some(id);
        jobs::spawn_peek(self.tx.clone(), id, session, pending);
    }

    /// The plan is ready: a run that would write something is shown first, one that would not goes on.
    fn on_planned(&mut self, pending: Pending) {
        let writes = pending.preview.as_ref().is_some_and(Preview::writes);
        if !writes {
            self.start(pending);
        } else if let Some(work) = self.work_mut() {
            work.phase = Phase::Confirm(pending);
        }
    }

    pub(super) fn start(&mut self, mut pending: Pending) {
        let id = self.new_job();
        let total = pending.targets.len();
        let kind = pending.kind;
        let Some(work) = self.work_mut() else {
            return;
        };
        work.phase = Phase::Running {
            kind,
            done: 0,
            total,
        };
        self.running = Some(id);
        let tx = self.tx.clone();
        let dirs = self.dirs.clone();
        let bridges = self
            .session
            .as_ref()
            .map(|session| session.workspace.settings.config().targets.clone())
            .unwrap_or_default();
        let plan = pending.plan.take();
        let install = pending.install.take();
        let agents = pending.agents.take();
        let list = std::mem::take(&mut pending.list).into_vec();
        let Some(rel) = self
            .session
            .as_ref()
            .map(|session| session.workspace.settings.manifest_path())
        else {
            self.running = None;
            if let Some(work) = self.work_mut() {
                work.phase = Phase::Failed("internal error: no session for the run".to_string());
            }
            return;
        };
        match (kind, plan, install) {
            (Kind::Remove, _, _) => jobs::spawn_remove(tx, id, dirs, rel, pending),
            (Kind::Agents, _, _) if agents.is_some() => {
                if let Some(agents) = agents {
                    jobs::spawn_agents(tx, id, dirs, *agents);
                }
            }
            (_, Some(plan), Some(install)) => {
                let job = install::InstallJob {
                    kind,
                    plan,
                    install,
                    bridges,
                    agents,
                    list,
                };
                install::spawn_install(tx, id, dirs, job);
            }
            (Kind::Sync | Kind::Push, Some(plan), None) => {
                jobs::spawn_apply(tx, id, dirs, kind, plan);
            }
            _ => {
                self.running = None;
                if let Some(work) = self.work_mut() {
                    work.phase = Phase::Failed("internal error: no plan for the run".to_string());
                }
            }
        }
    }

    /// The folder add or init asked for suits: the selection page of its skills opens.
    fn on_placed(&mut self, placed: Placed) {
        let mode = match placed.purpose {
            Purpose::Add => Mode::Add,
            Purpose::Init => Mode::Init,
        };
        let mut work = Work::new(mode);
        work.project = Some(placed.project);
        self.open_work(work);
    }

    pub(super) fn work_mut(&mut self) -> Option<&mut Work> {
        match &mut self.screen {
            Screen::Work(work) => Some(work),
            Screen::Menu(_)
            | Screen::Setup(_)
            | Screen::History(_)
            | Screen::Local(_)
            | Screen::Place(_) => None,
        }
    }

    fn history_mut(&mut self) -> Option<&mut History> {
        match &mut self.screen {
            Screen::History(history) => Some(history),
            Screen::Menu(_)
            | Screen::Setup(_)
            | Screen::Work(_)
            | Screen::Local(_)
            | Screen::Place(_) => None,
        }
    }

    /// Checks what undoing a run would do. Nothing is changed until the user has seen it.
    pub(super) fn plan_undo(&mut self, run: String) {
        let id = self.new_job();
        self.running = Some(id);
        if let Some(history) = self.history_mut() {
            history.phase = HistoryPhase::Planning;
        }
        jobs::spawn_undo_plan(self.tx.clone(), id, self.dirs.clone(), run);
    }

    /// The user said yes: bring the run back.
    pub(super) fn start_undo(&mut self, run: String) {
        let id = self.new_job();
        let Some(history) = self.history_mut() else {
            return;
        };
        let HistoryPhase::Confirm(view) = &history.phase else {
            return;
        };
        let total = view.lines.len();
        history.phase = HistoryPhase::Running { done: 0, total };
        self.running = Some(id);
        jobs::spawn_undo(self.tx.clone(), id, self.dirs.clone(), run, total);
    }
}
