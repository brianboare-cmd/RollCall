import { createContext, useContext, useState, useCallback, ReactNode } from "react";
import type { NavItemId } from "./navigation";

interface NavigationContextType {
  activeId: NavItemId;
  navigateTo: (id: NavItemId) => void;
}

const NavigationContext = createContext<NavigationContextType | undefined>(undefined);

export function NavigationProvider({
  children,
}: {
  children: ReactNode;
}) {
  const [activeId, setActiveId] = useState<NavItemId>("dashboard");
  const navigateTo = useCallback((id: NavItemId) => setActiveId(id), []);

  return (
    <NavigationContext.Provider value={{ activeId, navigateTo }}>
      {children}
    </NavigationContext.Provider>
  );
}

export function useNavigation() {
  const ctx = useContext(NavigationContext);
  if (!ctx) {
    throw new Error("useNavigation must be used within a NavigationProvider");
  }
  return ctx;
}
