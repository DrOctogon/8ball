# Story e29s03: Re-measure both samples

**type:** docs · **risk:** P2 (1 BCP) · **context:** e15 spike

## Requirements
- Every Ofgem workbook measured (`--iterate`, `timeout 600`, `/usr/bin/time -l`): time and peak
  memory before/after in a new "After e29" section of the spike, shares and values unchanged.
- First sample unchanged in shares and values.
- An honest statement whether the e29 targets (under 2 minutes and 1 GB; 100k formulas × 10k
  trials) are met. CHANGELOG updated.
