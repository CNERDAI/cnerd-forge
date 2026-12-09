export type DayPeriod = "AM" | "PM";

export interface LocalDateTimeParts {
  date: string;
  hour: string;
  minute: string;
  period: DayPeriod;
}

function pad(value: number) {
  return String(value).padStart(2, "0");
}

export function defaultLocalDateTimeParts(
  offsetMinutes = 60,
  base = new Date(),
): LocalDateTimeParts {
  const value = new Date(base.getTime() + offsetMinutes * 60_000);
  const hours = value.getHours();
  return {
    date: `${value.getFullYear()}-${pad(value.getMonth() + 1)}-${pad(value.getDate())}`,
    hour: pad(((hours + 11) % 12) + 1),
    minute: pad(value.getMinutes()),
    period: hours >= 12 ? "PM" : "AM",
  };
}

export function localDateTime(parts: LocalDateTimeParts): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(parts.date);
  const hour = Number(parts.hour);
  const minute = Number(parts.minute);
  if (
    !match ||
    !Number.isInteger(hour) ||
    hour < 1 ||
    hour > 12 ||
    !Number.isInteger(minute) ||
    minute < 0 ||
    minute > 59
  ) {
    return null;
  }

  const year = Number(match[1]);
  const month = Number(match[2]) - 1;
  const day = Number(match[3]);
  const hour24 = (hour % 12) + (parts.period === "PM" ? 12 : 0);
  const value = new Date(year, month, day, hour24, minute, 0, 0);

  if (
    value.getFullYear() !== year ||
    value.getMonth() !== month ||
    value.getDate() !== day ||
    value.getHours() !== hour24 ||
    value.getMinutes() !== minute
  ) {
    return null;
  }
  return value;
}
