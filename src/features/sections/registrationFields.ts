export const registrationFieldLabels = {
  attendee_id: "Attendee ID",
  email: "Email",
  phone: "Phone number",
  organisation: "Organisation",
  department: "Department or group",
} as const;

export type RegistrationField = keyof typeof registrationFieldLabels;

export const registrationChoices = Object.keys(registrationFieldLabels) as RegistrationField[];

export const registrationPresets: { label: string; fields: RegistrationField[] | null }[] = [
  { label: "Standard", fields: null },
  { label: "School", fields: ["attendee_id", "email", "phone"] },
  { label: "Organisation", fields: ["phone", "organisation"] },
];

export function matchesRegistrationPreset(value: RegistrationField[] | null, preset: RegistrationField[] | null) {
  if (!value || !preset) return value === preset;
  return value.length === preset.length && preset.every((field) => value.includes(field));
}

