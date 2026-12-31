//! Отчёт о сравнении.

use std::collections::BTreeMap;

use crate::compare::scan::{ChunkScanResult, ScannedCell};

/// Агрегированный отчёт о сравнении.
#[derive(Clone, Debug)]
pub struct ComparisonReport {
    /// Всего проверенных блоков.
    pub total_checked: usize,
    /// Совпало.
    pub matches: usize,
    /// Отсутствует.
    pub missing: usize,
    /// Неправильный блок.
    pub wrong_blocks: usize,
    /// Неправильное состояние.
    pub wrong_states: usize,
    /// Лишние блоки.
    pub extras: usize,
    /// Результат по чанкам.
    pub chunk_results: Vec<ChunkScanResult>,
}

impl ComparisonReport {
    /// Создать отчёт из результатов чанков.
    pub fn from_chunk_results(results: Vec<ChunkScanResult>) -> Self {
        let mut report = Self {
            total_checked: 0,
            matches: 0,
            missing: 0,
            wrong_blocks: 0,
            wrong_states: 0,
            extras: 0,
            chunk_results: results,
        };

        for chunk in &report.chunk_results {
            report.total_checked += chunk.total_checked();
            report.matches += chunk.matches;
            report.missing += chunk.missing;
            report.wrong_blocks += chunk.wrong_blocks;
            report.wrong_states += chunk.wrong_states;
            report.extras += chunk.extras;
        }

        report
    }

    /// Собрать отчёт заново из списка клеток (после точечного обновления).
    pub fn from_cells(cells: &[ScannedCell]) -> Self {
        let mut per_chunk: BTreeMap<(i32, i32), ChunkScanResult> = BTreeMap::new();
        for cell in cells {
            let key = (cell.world.x >> 4, cell.world.z >> 4);
            let entry = per_chunk.entry(key).or_insert_with(|| ChunkScanResult {
                chunk_x: key.0,
                chunk_z: key.1,
                matches: 0,
                missing: 0,
                wrong_blocks: 0,
                wrong_states: 0,
                extras: 0,
            });
            match cell.status {
                crate::compare::block_state::CellStatus::Match => entry.matches += 1,
                crate::compare::block_state::CellStatus::Missing => entry.missing += 1,
                crate::compare::block_state::CellStatus::WrongBlock => entry.wrong_blocks += 1,
                crate::compare::block_state::CellStatus::WrongState => entry.wrong_states += 1,
                crate::compare::block_state::CellStatus::Extra => entry.extras += 1,
                crate::compare::block_state::CellStatus::Unknown => {}
            }
        }
        Self::from_chunk_results(per_chunk.into_values().collect())
    }

    /// Update the aggregate counts after one cached cell changed status.
    pub fn adjust_cell(
        &mut self,
        old: Option<crate::compare::block_state::CellStatus>,
        new: Option<crate::compare::block_state::CellStatus>,
    ) {
        use crate::compare::block_state::CellStatus;
        let apply = |report: &mut Self, status: Option<CellStatus>, add: bool| {
            let delta = if add { 1 } else { -1 };
            let adjust = |slot: &mut usize, add: bool| {
                if add {
                    *slot += 1;
                } else {
                    *slot = slot.saturating_sub(1);
                }
            };
            match status {
                Some(CellStatus::Match) => adjust(&mut report.matches, add),
                Some(CellStatus::Missing) => adjust(&mut report.missing, add),
                Some(CellStatus::WrongBlock) => adjust(&mut report.wrong_blocks, add),
                Some(CellStatus::WrongState) => adjust(&mut report.wrong_states, add),
                Some(CellStatus::Extra) => adjust(&mut report.extras, add),
                _ => {}
            }
            let _ = delta;
        };
        apply(self, old, false);
        apply(self, new, true);
        self.total_checked = self.matches
            + self.missing
            + self.wrong_blocks
            + self.wrong_states
            + self.extras;
    }

    /// Процент выполнения (сколько блоков на месте).
    pub fn completion_percent(&self) -> f32 {
        if self.total_checked == 0 {
            return 0.0;
        }
        (self.matches as f32 / self.total_checked as f32) * 100.0
    }

    /// Основной статус.
    pub fn primary_status(&self) -> &str {
        if self.total_checked == 0 {
            "no_data"
        } else if self.wrong_blocks > 0 {
            "wrong_blocks"
        } else if self.missing > 0 {
            "incomplete"
        } else if self.wrong_states > 0 {
            "wrong_states"
        } else if self.extras > 0 {
            "extra_blocks"
        } else {
            "complete"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::block_state::CellStatus;
    use crate::compare::scan::ScannedCell;
    use crate::schematic::transform::LocalBlockPos;

    fn cell(x: i32, status: CellStatus) -> ScannedCell {
        ScannedCell {
            world: LocalBlockPos::new(x, 64, 0),
            schematic: LocalBlockPos::new(x, 0, 0),
            status,
        }
    }

    #[test]
    fn adjust_cell_updates_counts_in_constant_time() {
        let cells = vec![
            cell(0, CellStatus::Match),
            cell(1, CellStatus::Missing),
            cell(2, CellStatus::WrongBlock),
            cell(3, CellStatus::Extra),
        ];
        let mut report = ComparisonReport::from_cells(&cells);
        assert_eq!((report.matches, report.missing, report.wrong_blocks, report.extras), (1, 1, 1, 1));
        report.adjust_cell(Some(CellStatus::Missing), Some(CellStatus::Match));
        assert_eq!((report.matches, report.missing, report.wrong_blocks, report.extras), (2, 0, 1, 1));
        report.adjust_cell(Some(CellStatus::WrongBlock), Some(CellStatus::WrongState));
        assert_eq!((report.wrong_blocks, report.wrong_states), (0, 1));
        report.adjust_cell(Some(CellStatus::Extra), None);
        assert_eq!(report.extras, 0);
        assert_eq!(report.total_checked, 3);
    }
}
