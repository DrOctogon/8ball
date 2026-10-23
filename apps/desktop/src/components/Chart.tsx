import { useEffect, useRef } from "react";
import * as echarts from "echarts/core";
import { BarChart, CustomChart, LineChart, ScatterChart } from "echarts/charts";
import { BrushComponent, GridComponent, LegendComponent, MarkAreaComponent, MarkLineComponent, ToolboxComponent, TooltipComponent } from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";

echarts.use([BarChart, LineChart, CustomChart, ScatterChart, LegendComponent, GridComponent, TooltipComponent, BrushComponent, ToolboxComponent, MarkLineComponent, MarkAreaComponent, CanvasRenderer]);

type Props = {
  option: echarts.EChartsCoreOption;
  height: number | string;
  onBrush?: (range: [number, number] | null) => void;
};

/// Thin ECharts wrapper: resizes with its container, keeps one instance per mount.
export function Chart({ option, height, onBrush }: Props) {
  const el = useRef<HTMLDivElement>(null);
  const chart = useRef<echarts.ECharts | null>(null);
  const brushRef = useRef(onBrush);
  brushRef.current = onBrush;

  useEffect(() => {
    if (!el.current) return;
    const c = echarts.init(el.current, undefined, { renderer: "canvas" });
    chart.current = c;
    const ro = new ResizeObserver(() => c.resize());
    ro.observe(el.current);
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
  };
}
