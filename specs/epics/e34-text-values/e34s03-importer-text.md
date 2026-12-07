# Story e34s03: The importer converts text-valued cells

**type:** feature · **risk:** P1 (3 BCP, never silently wrong) · **context:** eightball-excel translate/import, measure

## Requirements

#### MODIFIED: Excel import
- Formula cells whose result is text (directly or through precedents) are translated with e34s01/
  e34s02 operations instead of the refusals `text value` and `text value (via precedents)`.
- Mixed cells keep the display-text fallback (one type per node).
- Refused when uncertain: locale-dependent TEXT formats, number→text outside the General subset,
  wildcards, uncertain text order.
- The measure compares text cells with their cached text exactly.

## Verification
- Fixture workbooks (LibreOffice-recalculated) per converted pattern; first-sample measure: 0 value
  mismatches, share unchanged or better.
