export interface GroupedItem<T> {
  label: string;
  items: T[];
}

export function groupByInitialLabel<T>(
  items: T[],
  getName: (item: T) => string,
): GroupedItem<T>[] {
  const groups = new Map<string, T[]>();

  for (const item of items) {
    const name = getName(item).trim();
    const firstCharacter = name.charAt(0).toUpperCase();
    const label = /[A-Z]/.test(firstCharacter) ? firstCharacter : '#';
    const group = groups.get(label) ?? [];

    group.push(item);
    groups.set(label, group);
  }

  return [...groups.entries()]
    .sort(([left], [right]) => {
      if (left === '#') return 1;
      if (right === '#') return -1;

      return left.localeCompare(right);
    })
    .map(([label, groupedItems]) => ({
      label,
      items: groupedItems.sort((left, right) =>
        getName(left).localeCompare(getName(right), undefined, { sensitivity: 'base' }),
      ),
    }));
}
