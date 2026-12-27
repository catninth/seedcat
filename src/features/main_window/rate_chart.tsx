import { useEffect, useReducer, useState } from 'react';
import { Icon } from '@/components/icon';
import { formatDuration, formatRate } from '@/logic/format';
import { chartMaximum, chartPath, rateAt } from '@/logic/rate_chart';
import { HISTORY_SECONDS, type RateHistory } from '@/logic/rate_history';

export function RateChart({ history, series }: { history: RateHistory; series: string }) {
  const [, redraw] = useReducer((count: number) => count + 1, 0);
  const [position, setPosition] = useState(HISTORY_SECONDS);
  useEffect(() => {
    const timer = setInterval(redraw, 1000);
    return () => clearInterval(timer);
  }, []);
  const now = Date.now();
  const samples = history.read(series);
  const maximum = chartMaximum(samples);
  const secondsAgo = HISTORY_SECONDS - position;
  const rates = rateAt(samples, now - secondsAgo * 1000);
  const when = secondsAgo ? `${formatDuration(secondsAgo)} ezelőtt` : 'Most';
  return (
    <div className="chart">
      <div className="readout">
        <strong>{when}</strong>
        <span className="color-down"><Icon name="download" size={15} />Letöltés {formatRate(rates.down)}</span>
        <span className="color-up"><Icon name="upload" size={15} />Feltöltés {formatRate(rates.up)}</span>
      </div>
      <div className="plot" onMouseMove={event => {
        const box = event.currentTarget.getBoundingClientRect();
        setPosition(Math.round(Math.max(0, Math.min(1, (event.clientX - box.left) / box.width)) * HISTORY_SECONDS));
      }}>
        <svg viewBox="0 0 300 100" preserveAspectRatio="none" role="img" aria-label="Letöltés és feltöltés az utolsó 5 percben">
          <path d="M0 .5H300M0 50H300M0 99.5H300" stroke="var(--line)" vectorEffect="non-scaling-stroke" />
          {(['down', 'up'] as const).map(rate => <path key={rate} d={chartPath(samples, rate, now, maximum, 300, 100)} fill="none" stroke={`var(--${rate})`} strokeWidth="2" vectorEffect="non-scaling-stroke" />)}
          <path d={`M${position} 0V100`} stroke="var(--ink)" vectorEffect="non-scaling-stroke" />
        </svg>
        <span style={{ top: 0 }}>{formatRate(maximum)}</span>
        <span style={{ top: 'calc(50% - 8px)' }}>{formatRate(maximum / 2)}</span>
      </div>
      <input type="range" min={0} max={HISTORY_SECONDS} step={5} value={position} aria-label="Időpont" aria-valuetext={`${when}, letöltés ${formatRate(rates.down)}, feltöltés ${formatRate(rates.up)}`} onChange={event => setPosition(Number(event.target.value))} />
      <div className="axis"><span>5 perce</span><span>most</span></div>
    </div>
  );
}
