// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The validator on a thread of its own.
//!
//! A validator is bound to the thread it is used on and keeps what it has
//! compiled. It therefore lives on one thread for as long as the application
//! runs; whoever wants an invoice checked sends it there and waits for the
//! answer. The thread keeps no document: the checks open in the window are
//! held by [`CheckSession`](super::session::CheckSession).

use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use doc2einvoice_validation::Profile;

use super::checker::Checker;
use super::document::Document;
use super::outcome::{InvoiceCheck, Refusal};

/// Name of the thread, as debuggers and crash reports show it.
const THREAD_NAME: &str = "validation";

/// What the validation thread is asked to do: check a document as the
/// profile given, or as the one it suggests where none is.
struct Job {
    document: Arc<Document>,
    profile: Option<Profile>,
    reply: Sender<Result<InvoiceCheck, Refusal>>,
}

/// The way to the validation thread. Clones lead to the same thread; it ends
/// when the last of them is dropped.
#[derive(Debug, Clone)]
pub struct ValidationService {
    jobs: Sender<Job>,
}

impl ValidationService {
    /// Starts the validation thread.
    ///
    /// # Errors
    ///
    /// Returns the error of the operating system if the thread cannot be
    /// started.
    pub fn start() -> io::Result<Self> {
        let (jobs, received) = mpsc::channel();
        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || serve(&received))?;
        Ok(Self { jobs })
    }

    /// Checks a document as the given profile, or as the one its
    /// specification identifier suggests.
    ///
    /// # Errors
    ///
    /// Returns the [`Refusal`] that says why the document was not checked. A
    /// thread that is gone, which only a failure inside it can cause, is an
    /// internal failure.
    pub fn check(
        &self,
        document: Arc<Document>,
        profile: Option<Profile>,
    ) -> Result<InvoiceCheck, Refusal> {
        let (reply, answer) = mpsc::channel();
        self.jobs
            .send(Job {
                document,
                profile,
                reply,
            })
            .map_err(|_| Refusal::Internal)?;
        answer.recv().map_err(|_| Refusal::Internal)?
    }
}

/// The validation thread: answers one request after the other until nobody
/// can send any more.
fn serve(jobs: &Receiver<Job>) {
    let mut checker = Checker::new();
    for job in jobs {
        let answer = checker.check(&job.document, job.profile);
        // Whoever asked may have stopped waiting; then the answer is of no use.
        let _ = job.reply.send(answer);
    }
}
