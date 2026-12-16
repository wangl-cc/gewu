//! Which analyses the column page shows for a column, and loading them together.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Section {
    Overview,
    Statistics,
    Distribution,
    Values,
    Lengths,
    Structure,
}

impl Section {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Statistics => "Statistics",
            Self::Distribution => "Distribution",
            Self::Values => "Values",
            Self::Lengths => "Lengths",
            Self::Structure => "Structure",
        }
    }
}

/// A section follows the current column's default until the user explicitly toggles it.
#[derive(Clone, Copy, Default)]
pub(super) struct SectionExpansion {
    overview: Option<bool>,
    statistics: Option<bool>,
    distribution: Option<bool>,
    values: Option<bool>,
    lengths: Option<bool>,
    structure: Option<bool>,
}

impl SectionExpansion {
    pub(super) fn set(&mut self, section: Section, expanded: bool) {
        let choice = match section {
            Section::Overview => &mut self.overview,
            Section::Statistics => &mut self.statistics,
            Section::Distribution => &mut self.distribution,
            Section::Values => &mut self.values,
            Section::Lengths => &mut self.lengths,
            Section::Structure => &mut self.structure,
        };
        *choice = Some(expanded);
    }

    fn available(self, column: &ColumnInfo) -> impl Iterator<Item = (Section, bool)> {
        let a = column.analysis;
        [
            (Section::Overview, true, self.overview.unwrap_or(true)),
            (
                Section::Statistics,
                a.statistics,
                self.statistics.unwrap_or(a.distribution),
            ),
            (
                Section::Distribution,
                a.distribution,
                self.distribution.unwrap_or(true),
            ),
            (
                Section::Values,
                a.values,
                self.values.unwrap_or(!a.distribution),
            ),
            (Section::Lengths, a.lengths, self.lengths.unwrap_or(false)),
            (
                Section::Structure,
                a.structure,
                self.structure.unwrap_or(false),
            ),
        ]
        .into_iter()
        .filter_map(|(section, available, expanded)| available.then_some((section, expanded)))
    }
}

pub(super) enum SectionData {
    Overview(u64),
    Statistics(Arc<NumericStatistics>),
    Distribution(Arc<RangeHistogram>),
    Values {
        distinct: u64,
        rows: Vec<(SharedString, u64)>,
    },
    Lengths(Arc<LengthSummary>),
    Structure(Vec<AnalysisField>),
}

pub(super) struct ColumnResults {
    pub(super) column: ColumnInfo,
    pub(super) sections: Vec<(Section, Option<gewu_core::Result<SectionData>>)>,
}

impl ColumnResults {
    pub(super) fn load(
        snapshot: &AppliedView,
        col: ColumnInfo,
        settings: InspectorSettings,
        scale: AxisScale,
    ) -> Self {
        let id = col.id;
        let cache = snapshot.analyses();
        let sections = settings
            .expansion
            .available(&col)
            .map(|(section, expanded)| {
                let result = expanded.then(|| match section {
                    Section::Overview => cache.count_nulls(id).map(SectionData::Overview),
                    Section::Statistics => cache.statistics(id).map(SectionData::Statistics),
                    Section::Distribution => cache
                        .distribution_with_ranges(id, settings.bins, scale)
                        .map(SectionData::Distribution),
                    Section::Values => cache.values(id).map(|s| SectionData::Values {
                        distinct: s.distinct_count,
                        rows: s
                            .values
                            .iter()
                            .map(|v| (crate::ui::preview::value_preview(&v.label), v.count))
                            .collect(),
                    }),
                    Section::Lengths => cache.lengths(id, settings.bins).map(SectionData::Lengths),
                    Section::Structure => snapshot
                        .dataset()
                        .column_structure(id)
                        .map(SectionData::Structure),
                });
                (section, result)
            })
            .collect();
        Self {
            column: col,
            sections,
        }
    }
}

#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
