export interface RateSample {
  time: number;
  down: number;
  up: number;
}

export const HISTORY_SECONDS = 300;

export class RateHistory {
  private readonly samples = new Map<string, RateSample[]>();

  record(key: string, sample: RateSample): void {
    const series = this.samples.get(key);
    if (!series) {
      if (sample.down || sample.up) this.samples.set(key, [sample]);
      return;
    }
    series.push(sample);
    while (series[0]!.time < sample.time - HISTORY_SECONDS * 1000) series.shift();
    if (series.every(item => !item.down && !item.up)) this.samples.delete(key);
  }

  read(key: string): readonly RateSample[] {
    return this.samples.get(key) ?? [];
  }
}
