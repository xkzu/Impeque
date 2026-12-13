//! Hilo de trabajo: analiza o limpia sin congelar la ventana.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use impeque::category::{Category, CleanOptions};
use impeque::error::CategoryError;
use impeque::walker::{CleanReport, ScanSummary};

/// Qué hacer con las categorías elegidas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Scan,
    Clean,
}

/// Error de categoría reducido a lo que la UI necesita para traducirlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    RootUnavailable,
    UnsafeRoot,
    RecycleBin,
}

impl From<&CategoryError> for FailureKind {
    fn from(error: &CategoryError) -> Self {
        match error {
            CategoryError::RootUnavailable { .. } => Self::RootUnavailable,
            CategoryError::UnsafeRoot(_) => Self::UnsafeRoot,
            CategoryError::RecycleBin(_) => Self::RecycleBin,
        }
    }
}

/// Resultado de una categoría.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Scanned(ScanSummary),
    Cleaned(CleanReport),
}

/// Mensajes del hilo de trabajo a la UI.
#[derive(Debug)]
pub enum WorkerEvent {
    Started(usize),
    Finished(usize, Result<Outcome, FailureKind>),
    Done,
}

/// Lanza el trabajo en un hilo y devuelve el canal por el que llegan los avances.
pub fn spawn(
    job: Job,
    targets: Vec<(usize, Arc<dyn Category>)>,
    options: CleanOptions,
    ctx: eframe::egui::Context,
) -> Receiver<WorkerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for (index, category) in targets {
            send(&tx, &ctx, WorkerEvent::Started(index));
            let result = run_one(job, category.as_ref(), options);
            send(&tx, &ctx, WorkerEvent::Finished(index, result));
        }
        send(&tx, &ctx, WorkerEvent::Done);
    });
    rx
}

fn run_one(
    job: Job,
    category: &dyn Category,
    options: CleanOptions,
) -> Result<Outcome, FailureKind> {
    let result = match job {
        Job::Scan => category.scan(&options).map(Outcome::Scanned),
        Job::Clean => category.clean(&options).map(Outcome::Cleaned),
    };
    result.map_err(|error| {
        log::warn!("{:?}: {error}", category.info().id);
        FailureKind::from(&error)
    })
}

fn send(tx: &Sender<WorkerEvent>, ctx: &eframe::egui::Context, event: WorkerEvent) {
    // Si la ventana ya se cerró no hay nadie escuchando, y no pasa nada.
    if tx.send(event).is_ok() {
        ctx.request_repaint();
    }
}
