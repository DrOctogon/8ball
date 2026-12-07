# Story e34s02: Text keys and text cells in lookups

**type:** feature · **risk:** P1 (3 BCP) · **context:** eightball-model TableCell, eightball-formula lookups

## Requirements

#### ADDED: Text in tables and lookups
- A table input cell may be text; such a table compiles to TABLE like tables with node references.
- VLOOKUP/HLOOKUP/MATCH with a text key: exact match case-insensitive, no wildcards (refused when
  literal, an error per trial otherwise); approximate match with the e27 collation subset (moved
  from the importer), uncertain orders refused (constant) or an error (per trial).
- A lookup returning text cells is a text node (constant index, returned line all text, else E028).
- XLOOKUP(key, lookup, return, [if_not_found]) exact match.

## Verification
- Unit tests; LibreOffice fixture (lookups with text keys, approximate text order).
- Templates identical.
