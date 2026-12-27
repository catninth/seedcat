import { HISTORY_SECONDS, type RateSample } from '@/logic/rate_history';

const STEPS = [1, 2, 5, 10, 20, 50, 100, 200, 500];

export function chartMaximum(samples: readonly RateSample[]): number {
  const highest = samples.reduce((max, sample) => Math.max(max, sample.down, sample.up), 0);
  for (let unit = 1024; ; unit *= 1024) {
    const step = STEPS.find(value => value * unit >= highest);
    if (step) return step * unit;
  }
}

export function chartPath(samples: readonly RateSample[], rate: 'down' | 'up', now: number, maximum: number, width: number, height: number): string {
  const start = now - HISTORY_SECONDS * 1000;
  const shown = samples.filter(sample => sample.time >= start);
  const y = (value: number): string => (height - 1 - value / maximum * (height - 2)).toFixed(1);
  const x = (time: number): string => ((time - start) / (HISTORY_SECONDS * 1000) * width).toFixed(1);
  if (!shown.length) return `M0 ${y(0)}H${width}`;
  const points = shown.map(sample => `L${x(sample.time)} ${y(sample[rate])}`).join('');
  return `M0 ${y(0)}H${x(shown[0]!.time)}${points}`;
}

export function rateAt(samples: readonly RateSample[], time: number): { down: number; up: number } {
  const nearest = samples.reduce<RateSample | null>((best, sample) => best && Math.abs(best.time - time) <= Math.abs(sample.time - time) ? best : sample, null);
  return nearest && Math.abs(nearest.time - time) <= 2500 ? { down: nearest.down, up: nearest.up } : { down: 0, up: 0 };
}
