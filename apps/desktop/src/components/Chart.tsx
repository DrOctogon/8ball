import { useEffect, useRef } from "react";
import * as echarts from "echarts/core";
import { BarChart, CustomChart, LineChart, ScatterChart } from "echarts/charts";
import { BrushComponent, GridComponent, LegendComponent, MarkAreaComponent, MarkLineComponent, TitleComponent, ToolboxComponent, TooltipComponent } from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";

echarts.use([BarChart, LineChart, CustomChart, ScatterChart, LegendComponent, GridComponent, TooltipComponent, BrushComponent, ToolboxComponent, MarkLineComponent, MarkAreaComponent, TitleComponent, CanvasRenderer]);

type Props = {
  option: echarts.EChartsCoreOption;
  height: number | string;
  onBrush?: (range: [number, number] | null) => void;
  /// Click on a data point whose value's third element is an index.
  onPick?: (index: number) => void;
};

/// Thin ECharts wrapper: resizes with its container, keeps one instance per mount.
export function Chart({ option, height, onBrush, onPick }: Props) {
  const el = useRef<HTMLDivElement>(null);
  const chart = useRef<echarts.ECharts | null>(null);
  const brushRef = useRef(onBrush);
  brushRef.current = onBrush;
  const pickRef = useRef(onPick);
  pickRef.current = onPick;

  useEffect(() => {
    if (!el.current) return;
    const c = echarts.init(el.current, undefined, { renderer: "canvas" });
    chart.current = c;
    const ro = new ResizeObserver(() => c.resize());
    ro.observe(el.current);
    c.on("click", (e: unknown) => {
      const v = (e as { value?: unknown }).value;
      if (Array.isArray(v) && typeof v[2] === "number") pickRef.current?.(v[2]);
    });
    c.on("brushEnd", (e: unknown) => {
      const areas = (e as { areas?: { coordRange?: [number, number] }[] }).areas ?? [];
      brushRef.current?.(areas[0]?.coordRange ?? null);
    });
    return () => {
      ro.disconnect();
      c.dispose();
    };
  }, []);

  useEffect(() => {
    chart.current?.setOption(option, { notMerge: true, lazyUpdate: true });
  }, [option]);

  return <div ref={el} style={{ height, width: "100%" }} />;
}

/// Colors read from CSS custom properties so charts follow the theme.
export function themeColors() {
  const s = getComputedStyle(document.documentElement);
  const v = (n: string) => s.getPropertyValue(n).trim();
  return {
    text: v("--text"),
    muted: v("--muted"),
    line: v("--line"),
    forecast: v("--forecast"),
    assumption: v("--assumption"),
    faint: v("--faint"),
    warn: v("--warn"),
    bad: v("--bad"),
    // Chart semantics (e47s01): neutral low/high input, outcome direction, single series.
    low: v("--chart-low"),
    high: v("--chart-high"),
    neg: v("--chart-neg"),
    pos: v("--chart-pos"),
    series: v("--chart-series"),
  };
}
