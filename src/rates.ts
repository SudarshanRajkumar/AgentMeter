export function size(rate: number) {
  if (rate < 1024) return Math.round(rate) + " B/s";
  if (rate < 1048576) return (rate / 1024).toFixed(1) + " KB/s";
  return (rate / 1048576).toFixed(1) + " MB/s";
}
