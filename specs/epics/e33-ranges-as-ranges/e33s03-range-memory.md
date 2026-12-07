# Story e33s03: Range memory in the engine and the import

**type:** perf · **risk:** P1 (5 BCP) · **context:** eightball-formula, eightball-excel import

## Requirements

#### MODIFIED: Large imports
- Driven by measurement after e33s02 (peak RSS by phase on the Supplementary workbook), the
  remaining per-cell costs: range cells that are constants written inline as numbers instead of
  input nodes where no other formula reads them (if values and report stay identical); the
  translation's cell lists shared between readers; the model compiled once by the import (not
  twice); the workbook's values and formula text released after `build`, the report's formula
  text generated on demand.
- Results unchanged (shares, reasons, values; templates bit-identical).

## Verification
- Measure outputs identical; Supplementary under 1 GB peak, full Ofgem under 2 minutes, or what
  remains recorded.
