//! A failed payload budget is still a failed build, but does not erase fresh diagnostic evidence.
use crate::BuildReport;
use brain_mcp::Json;

/// The phase of a build that wrote all of dist/ but failed budget.viewKB.
pub(crate) const BUDGET_PHASE: &str = "budget";

pub(crate) struct Assessment {
    pub report: BuildReport,
    pub budget_error: Option<String>,
    /// Routes within 2% of budget.viewKB: they pass here and can fail where the environment's values are longer.
    pub budget_warnings: Vec<String>,
}
impl Assessment {
    /// A budget failure is phase `budget`: dist/ is complete and only over budget.viewKB, so `brain build` exits 4
    /// instead of 2 and a deploy script can tell "complete but heavy" from "no usable output".
    pub fn into_report(self) -> Result<BuildReport, crate::BuildError> {
        match self.budget_error {
            Some(error) => Err(crate::BuildError { message: error, phase: BUDGET_PHASE, diagnostics: Vec::new() }),
            None => Ok(self.report),
        }
    }
    pub fn doctor_json(&self) -> Json {
        let mut fields = vec![
            ("ok".into(), Json::Bool(self.budget_error.is_none())),
            ("freshOutput".into(), Json::Bool(true)),
            ("signature".into(), Json::str(&self.report.signature)),
            ("files".into(), Json::Num(self.report.files.len() as f64)),
            ("budget".into(), Json::Obj([("ok".to_string(), Json::Bool(self.budget_error.is_none()))].into_iter()
                .chain((!self.budget_warnings.is_empty()).then(|| ("warnings".to_string(), Json::Arr(self.budget_warnings.iter().map(|w| Json::str(w)).collect()))))
                .collect())),
        ];
        if let Some(error) = &self.budget_error {
            fields.push(("error".into(), Json::str(error)));
            fields.push(("report".into(), crate::build_json(&self.report).get("report").cloned().unwrap_or(Json::Arr(vec![]))));
            fields.push(("ledger".into(), Json::Arr(self.report.ledger.clone())));
        }
        Json::Obj(fields)
    }
}
