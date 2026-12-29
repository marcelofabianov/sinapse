const number = (value: number, digits: number) =>
  value.toLocaleString('pt-BR', { minimumFractionDigits: digits, maximumFractionDigits: digits });

export const percent = (value: number) => `${number(value, !Number.isInteger(value) && value < 9.95 ? 1 : 0)}%`;

export const celsius = (value: number | null) => (value === null ? '—' : `${number(value, 0)} °C`);

export function bytes(value: number): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let index = 0;
  while (value >= 1000 && index < units.length - 1) {
    value /= 1024;
    index += 1;
  }
  return `${number(value, index > 0 && value < 10 ? 1 : 0)} ${units[index]}`;
}

export const rate = (value: number) => `${bytes(value)}/s`;

export function duration(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  if (minutes < 1) return `${seconds} s`;
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ${minutes % 60} min`;
  return `${Math.floor(hours / 24)} d ${hours % 24} h`;
}

export function compact(value: number): string {
  if (value < 1_000) return number(value, 0);
  if (value < 1_000_000) return `${number(value / 1_000, 0)} mil`;
  return `${number(value / 1_000_000, 1)} mi`;
}

export const plural = (count: number, one: string, many: string) =>
  `${number(count, 0)} ${count === 1 ? one : many}`;
