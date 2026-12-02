use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};
use tokio::sync::oneshot;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum DropAction {
    Send,
    Replace,
    KeepBoth,
    Skip,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DropRow {
    id: usize,
    name: String,
    is_directory: bool,
    source_hint: Option<String>,
    status: DropStatus,
    alternate_name: String,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum DropStatus {
    New,
    ExistingFile,
    OtherConflict,
}

impl DropRow {
    fn allows(&self, action: DropAction) -> bool {
        match self.status {
            DropStatus::New => matches!(action, DropAction::Send | DropAction::Skip),
            DropStatus::ExistingFile => action != DropAction::Send,
            DropStatus::OtherConflict => matches!(action, DropAction::KeepBoth | DropAction::Skip),
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DropReview {
    pub language: String,
    pub destination: String,
    pub rows: Vec<DropRow>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DropDecision {
    id: usize,
    action: DropAction,
}

struct PendingReview {
    owner: String,
    review: DropReview,
    result: oneshot::Sender<Vec<DropDecision>>,
}

#[derive(Default)]
pub struct DropReviews(Mutex<HashMap<String, PendingReview>>);

impl DropReviews {
    pub fn insert(
        &self,
        label: &str,
        owner: &str,
        review: DropReview,
    ) -> Result<oneshot::Receiver<Vec<DropDecision>>, String> {
        let mut ids = HashSet::new();
        if review.rows.is_empty()
            || review.rows.len() > 10_000
            || review.rows.iter().any(|row| !ids.insert(row.id))
        {
            return Err("Invalid upload review.".into());
        }
        let (result, receiver) = oneshot::channel();
        self.0
            .lock()
            .map_err(|e| e.to_string())?
            .insert(label.into(), PendingReview { owner: owner.into(), review, result });
        Ok(receiver)
    }

    pub fn get(&self, label: &str) -> Option<DropReview> {
        self.0.lock().ok()?.get(label).map(|pending| pending.review.clone())
    }

    pub fn submit(&self, label: &str, decisions: Vec<DropDecision>) -> Result<(), String> {
        let mut reviews = self.0.lock().map_err(|e| e.to_string())?;
        let pending = reviews.get(label).ok_or("This upload review has expired.")?;
        let rows: HashMap<_, _> = pending.review.rows.iter().map(|row| (row.id, row)).collect();
        let mut seen = HashSet::new();
        if decisions.len() > rows.len()
            || decisions.iter().any(|decision| {
                !seen.insert(decision.id)
                    || !rows.get(&decision.id).is_some_and(|row| row.allows(decision.action))
            })
        {
            return Err("Invalid upload decision.".into());
        }
        reviews.remove(label).unwrap().result.send(decisions).map_err(|_| "The upload window closed.".into())
    }

    pub fn close(&self, label: &str) -> Vec<String> {
        let Ok(mut reviews) = self.0.lock() else { return Vec::new() };
        reviews.remove(label);
        let owned = reviews
            .iter()
            .filter(|(_, review)| review.owner == label)
            .map(|(label, _)| label.clone())
            .collect::<Vec<_>>();
        for label in &owned {
            reviews.remove(label);
        }
        owned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_review_window_can_submit_and_invalid_replacements_leave_review_open() {
        let reviews = DropReviews::default();
        let row = DropRow {
            id: 1,
            name: "example".into(),
            status: DropStatus::OtherConflict,
            is_directory: false,
            source_hint: None,
            alternate_name: "example (2)".into(),
        };
        let mut result = reviews
            .insert(
                "drop",
                "main",
                DropReview { language: "en".into(), destination: "/".into(), rows: vec![row] },
            )
            .unwrap();
        assert!(reviews.submit("main", vec![]).is_err());
        assert!(reviews.submit("drop", vec![DropDecision { id: 1, action: DropAction::Replace }]).is_err());
        assert!(reviews.get("drop").is_some());
        reviews.submit("drop", vec![DropDecision { id: 1, action: DropAction::KeepBoth }]).unwrap();
        assert_eq!(result.try_recv().unwrap()[0].action, DropAction::KeepBoth);
    }

    #[test]
    fn closing_either_window_cancels_pending_confirmation() {
        let reviews = DropReviews::default();
        let row = DropRow {
            id: 1,
            name: "example".into(),
            status: DropStatus::New,
            alternate_name: String::new(),
            is_directory: false,
            source_hint: None,
        };
        let review = DropReview { language: "en".into(), destination: "/".into(), rows: vec![row] };
        let mut child_closed = reviews.insert("drop-1", "main", review.clone()).unwrap();
        let mut owner_closed = reviews.insert("drop-2", "main", review).unwrap();
        assert!(reviews.close("drop-1").is_empty());
        assert!(child_closed.try_recv().is_err());
        assert_eq!(reviews.close("main"), ["drop-2"]);
        assert!(owner_closed.try_recv().is_err());
    }
}
