# Analyse

Statistical tests, regression, classification and estimates from sales data.

## Hypothesis tests on data columns

```sh norun illustrative file names (trial.csv, survey.csv, plants.csv): use your own data
8ball test trial.csv --kind t --value score --group arm          # Welch t-test, two groups
8ball test trial.csv --kind paired_t --value before --value2 after
8ball test survey.csv --kind chi_square --value region --group answer
8ball test plants.csv --kind tukey --value yield --group plant      # ANOVA + Tukey HSD pairs
8ball test trial.csv --kind t --value score --group arm --alternative greater
```

Kinds: `t` (Welch; `--equal-var` for Student), `paired_t`, `one_sample_t` (`--mu`), `mann_whitney`, `wilcoxon` (paired with `--value2`, else against `--mu`), `anova`, `kruskal`, `tukey` (ANOVA with Tukey HSD pairs), `dunn` (Kruskal-Wallis with Dunn's pairs), `chi_square` (two categorical columns), `pearson`, `spearman`, `kendall`. Tests are two-sided unless `--alternative less|greater` (t-tests, Mann-Whitney, Wilcoxon and correlations, as SciPy's `alternative`: `less` means the first group, the paired difference `value − value2` or the correlation is smaller). The result gives the statistic, degrees of freedom, p-value, an effect size with a conventional magnitude, n per group, the number of rows dropped for missing or non-numeric values, and a one-sentence reading at the 5% level (`--json` for everything). Too-small groups are an error that names the group.

Assumption checks are information, never a silent switch: Shapiro-Wilk normality per group (t-tests, ANOVA, Pearson), Levene equal variances (median-centred) and, for chi-square, cells with an expected count below 5.

P-values follow SciPy's automatic method choice: Mann-Whitney is exact without ties when a group has ≤ 8 values, otherwise a normal approximation with tie and continuity corrections; Wilcoxon is exact for n ≤ 50 without ties or zeros, an exact sign-flip permutation with ties or zeros up to n = 13, otherwise normal; Kendall tau-b is exact without ties up to n = 33 (above 1,000 rows, pairs are counted with Knight's O(n log n) algorithm, which gives the same counts as pair-by-pair comparison; samples of 2,000–40,000 rows match SciPy, `oracles/gen_kendall_large.py`); chi-square uses Yates' correction for 2×2 tables (Cramér's V is uncorrected). Statistics and p-values match SciPy 1.18 to 1e-8 (`oracles/gen_stats.py`; one-sided cases in `oracles/gen_stats2.py`).

Post-hoc comparisons, for after a significant ANOVA or Kruskal-Wallis test (the desktop offers them with a button), list every pair of groups. Tukey HSD (Tukey-Kramer for unequal groups) gives the mean difference, a simultaneous 95% confidence interval and a family-wise p-value from the studentized range distribution (computed by adaptive quadrature; matches `scipy.stats.tukey_hsd` to 1e-8). Dunn's test gives the mean-rank difference, a tie-corrected z and its p-value adjusted by Holm (default) or Bonferroni (`--p-adjust`); `p_unadjusted` keeps the raw value. The reading names the pairs that differ at the 5% family-wise level. Not included: Games-Howell, a group filter for more than two levels.

## Regression on data columns

```sh norun illustrative file names (sales.csv, churn.csv): use your own data
8ball regress sales.csv --y revenue --x price,advertising,region             # least squares
8ball regress sales.csv --y revenue --x price,region --reference region=north
8ball regress churn.csv --y churned --x tenure,plan --logistic                 # binary logistic
```

Every model has an intercept. Numeric columns enter as they are; text columns are categorical, coded as 0/1 dummies named `col[T.level]` for every level but the reference (the first in sorted order unless `--reference col=level`; naming a numeric column there makes it categorical). Rows with a missing value in any used column are dropped and counted.

Least squares reports each coefficient's estimate, standard error, t, p-value and 95% confidence interval, R², adjusted R², the F test, the residual standard error and two residual checks (information only): Shapiro-Wilk normality and Koenker's Breusch-Pagan test for constant variance. Logistic regression (Newton's method / IRLS with step halving) needs an outcome with exactly two values (the larger, numerically when both are numbers, is the event, reported as `event`) and reports z statistics, odds ratios with confidence intervals, the log-likelihood, McFadden's pseudo-R², the likelihood-ratio test against the intercept-only model and the number of iterations. Errors name a singular design (a duplicated or constant column), perfect or quasi-complete separation, a non-binary outcome and fewer rows than coefficients. Results match statsmodels `OLS` and `Logit` to 1e-8 (`oracles/gen_stats2.py`). MCP: `regression` (`file`, `y`, `x`, `logistic`, `reference`, `sheet`); Python: `eb.regress(file, y, x, logistic=False, reference=None, sheet=None)`; desktop: **Data → Regression**. Not included: interactions, weights, robust standard errors, prediction.

## ABC/XYZ classification

```sh norun illustrative file name (items.csv): use your own data
8ball classify items.csv --id sku --value units      # ABC by value share, XYZ by variability
```

Desktop: **Data → Classify (ABC/XYZ)** takes a long-format file (sheet, item, value and period columns, the four cut-offs with the CLI defaults), shows the 3×3 ABC/XYZ matrix with counts and a sortable per-item table, and **Export CSV…** writes the same file as `8ball classify --out`.

## Price elasticity and promotion lift

```sh norun illustrative file names (sales.csv, holidays.csv): use your own data
8ball estimate elasticity sales.csv --units units --price price --promotion promo --seasonality month --holidays holidays.csv
8ball estimate lift sales.csv --units units --promotion promo --seasonality month --dip-periods 2
```

Both read a sales history with one row per period (week, month, …) in time order; rows with a missing value in a used column are dropped and counted. Seasonality (`month`: calendar month; `week`: ISO week of the year) and holidays need a date column (`--time`, default: the first column of dates). `--holidays FILE` reads its first column of dates and adds a `holiday` term that is 1 in each period containing one, as `events_from` places events. Seasonal levels are dummy coded against the first in sorted order (`month[T.02]`, …).

**Elasticity** is least squares of ln(units) on ln(price): the `log_price` coefficient is the elasticity, the % change in units for a 1% change in price, with its standard error, t, p and 95% confidence interval. Optional terms: `--promotion` (a flag, non-zero = promoted; the feature/display effect beyond the price cut, in log units), `--depth` (the promotion's depth, e.g. 0.2), seasonality and holidays. Units and prices must be positive: zero-sales periods are refused with the period named (drop them with a `filter` prepare step; a log(1 + units) variant is not offered because it biases the elasticity). The whole regression comes back too (every term, R², adjusted R², F test, residual SE, Shapiro-Wilk and Breusch-Pagan checks) with a reading that says whether demand is elastic. Week dummies absorb holidays that fall in the same ISO week every year; that design is refused as singular, naming `holiday`.

**Lift** uses a regression baseline: least squares of units on a linear trend (`--no-trend` to drop it), seasonality and holidays, fitted to the *clean* periods, those neither promoted nor within `--dip-periods` after a promotion, and predicted for every period. Each run of consecutive promoted periods is one promotion; its lift is units / baseline − 1 over its periods and its post-promotion dip (pantry loading) the same ratio over the up to `--dip-periods` periods that follow (stopping at the next promotion). The average lift and average dip are means over promotions with standard errors and 95% t intervals (promotions − 1 degrees of freedom); at least 2 promotions are needed. The baseline regression is part of the result. A centred moving-average baseline is not offered: it needs a window choice and cannot model seasonality or holidays.

Both match statsmodels `OLS` (and pandas for the lift arithmetic) to 1e-8 (`oracles/gen_cpg.py`). MCP: `estimate_elasticity` (`file`, `units`, `price`, `promotion`, `depth`, `time`, `seasonality`, `holidays`, `sheet`) and `estimate_lift` (`file`, `units`, `promotion`, `time`, `seasonality`, `holidays`, `trend`, `dip_periods`, `sheet`); Python: `eb.estimate_elasticity(file, units, price, ...)`, `eb.estimate_lift(file, units, promotion, ...)`; desktop: **Data → Estimate**.

**In a model.** An `estimates:` entry names a data entry and the same options; an assumption with `from_estimate: {estimate, parameter, dist: normal | t}` draws `parameter` from Normal(estimate, standard error) or Student t with the regression's residual (elasticity) or promotions − 1 (lift) degrees of freedom. Parameters: `elasticity` or any coefficient term (`promotion`, `holiday`, `month[T.12]`, …) of an elasticity estimate; `average_lift` or `average_dip` of a lift estimate.

```yaml snippet
data:
  sales:    { source: data/beauty-mascara-weekly-sales.csv, time: week }
  holidays: { source: data/us-retail-holidays.csv, time: date }
estimates:
  mascara: { kind: elasticity, data: sales, units: units, price: price, promotion: promotion, seasonality: month, holidays: holidays }
assumptions:
  price_elasticity: { from_estimate: { estimate: mascara, parameter: elasticity } }
```

The estimate runs when the model runs, on the entry's table after its `prepare` steps (not `resample`), offline and deterministically, like a forecast behind `from_forecast`: refreshing a fetch-backed entry (`8ball data refresh`) or replacing the file re-estimates it, and nothing is cached in the model. The drawn coefficient behaves like any distribution (`truncate`, correlations, sensitivity, Latin hypercube). Templates: `beauty-trade-promotion-roi-estimated` (elasticity) and `beauty-product-launch-estimated` (lift and dip from an analogue product), on synthetic weekly sales generated by `scripts/gen_beauty_sales.py` with a fixed seed. The script's true values are recovered within the 95% intervals: elasticity −2.8 → −2.84 (−3.15 to −2.54), display effect 0.25 → 0.23 (0.14 to 0.31), holiday effect 0.15; lift +45% → +46.0% (+43.8% to +48.2%), dip about −10% → −9.1% (−10.3% to −7.9%) (test `estimates_recover_the_synthetic_truth`). Not included: cross-price elasticities, a log(1 + units) option, a moving-average baseline, store/SKU panels, promotion IDs other than consecutive runs.
