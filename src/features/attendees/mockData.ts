/**
 * Mock data for development previews only.
 *
 * This data is NOT persisted and does not represent actual application state.
 * It is used solely to preview the attendees UI during development.
 * Attendee IDs are unique within this dataset.
 * Remove or replace this file when integrating with the data layer.
 */

export interface Attendee {
  id: string;
  fullName: string;
  email: string;
  phone: string;
  organisation: string;
  department: string;
  status: "Active" | "Inactive";
  registrationDate: string;
}

export const MOCK_ATTENDEES: Attendee[] = [
  {
    id: "ATT-1001",
    fullName: "Ada Lovelace",
    email: "ada.lovelace@example.com",
    phone: "555-0101",
    organisation: "Lovelace Ltd",
    department: "Engineering",
    status: "Active",
    registrationDate: "2026-01-15",
  },
  {
    id: "ATT-1002",
    fullName: "Grace Hopper",
    email: "grace.hopper@example.com",
    phone: "555-0102",
    organisation: "Hopper Corp",
    department: "Software",
    status: "Active",
    registrationDate: "2026-01-16",
  },
  {
    id: "ATT-1003",
    fullName: "Alan Turing",
    email: "alan.turing@example.com",
    phone: "555-0103",
    organisation: "Turing Institute",
    department: "Research",
    status: "Active",
    registrationDate: "2026-01-20",
  },
  {
    id: "ATT-1004",
    fullName: "Margaret Hamilton",
    email: "margaret.hamilton@example.com",
    phone: "555-0104",
    organisation: "Hamilton Systems",
    department: "Engineering",
    status: "Inactive",
    registrationDate: "2026-02-03",
  },
  {
    id: "ATT-1005",
    fullName: "Katherine Johnson",
    email: "katherine.johnson@example.com",
    phone: "555-0105",
    organisation: "Johnson Space Center",
    department: "Operations",
    status: "Active",
    registrationDate: "2026-02-10",
  },
  {
    id: "ATT-1006",
    fullName: "Nikola Tesla",
    email: "nikola.tesla@example.com",
    phone: "555-0106",
    organisation: "Tesla Industries",
    department: "Electrical",
    status: "Active",
    registrationDate: "2026-02-18",
  },
  {
    id: "ATT-1007",
    fullName: "Marie Curie",
    email: "marie.curie@example.com",
    phone: "555-0107",
    organisation: "Curie Laboratory",
    department: "Science",
    status: "Active",
    registrationDate: "2026-03-01",
  },
  {
    id: "ATT-1008",
    fullName: "Charles Babbage",
    email: "charles.babbage@example.com",
    phone: "555-0108",
    organisation: "Babbage Engineering",
    department: "Mechanical",
    status: "Active",
    registrationDate: "2026-03-12",
  },
  {
    id: "ATT-1009",
    fullName: "Rosalind Franklin",
    email: "rosalind.franklin@example.com",
    phone: "555-0109",
    organisation: "Franklin Institute",
    department: "Research",
    status: "Active",
    registrationDate: "2026-03-22",
  },
  {
    id: "ATT-1010",
    fullName: "Alan Kay",
    email: "alan.kay@example.com",
    phone: "555-0110",
    organisation: "Kay Computing",
    department: "Software",
    status: "Active",
    registrationDate: "2026-04-05",
  },
  {
    id: "ATT-1011",
    fullName: "Barbara Liskov",
    email: "barbara.liskov@example.com",
    phone: "555-0111",
    organisation: "Liskov Systems",
    department: "Software",
    status: "Active",
    registrationDate: "2026-04-14",
  },
  {
    id: "ATT-1012",
    fullName: "Guido van Rossum",
    email: "guido.vanrossum@example.com",
    phone: "555-0112",
    organisation: "Van Rossum Foundation",
    department: "Software",
    status: "Active",
    registrationDate: "2026-04-28",
  },
];
