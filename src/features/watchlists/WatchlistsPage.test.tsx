// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import WatchlistsPage from "./WatchlistsPage";

const invoke=vi.hoisted(()=>vi.fn());
vi.mock("@tauri-apps/api/core",()=>({invoke}));

afterEach(()=>{cleanup();invoke.mockReset();});

describe("WatchlistsPage",()=>{
 it("creates a watchlist and presents the empty portfolio state",async()=>{
  let created=false;
  invoke.mockImplementation(async(command:string)=>{
   if(command==="list_watchlists")return created?[{watchlistId:"watch-1",name:"My Items",description:null,preferredCurrencyId:null,archivedAt:null,trackedItems:0,activeAlerts:0,unacknowledgedAlerts:0}]:[];
   if(command==="get_watchlist_alert_events")return [];
   if(command==="get_watchlist_alert_rules")return [];
   if(command==="create_watchlist"){created=true;return "watch-1";}
   if(command==="get_watchlist_entries")return [];
   if(command==="get_watchlist_portfolio_summary")return {watchlistId:"watch-1",trackedItems:0};
   return null;
  });
  render(<WatchlistsPage selectedLeague="Standard" initialItem={null} onConsumed={vi.fn()}/>);
  fireEvent.change(screen.getByRole("textbox",{name:"Watchlist name"}),{target:{value:"My Items"}});
  fireEvent.click(screen.getByRole("button",{name:"Create watchlist"}));
  expect((await screen.findAllByText("My Items")).length).toBeGreaterThanOrEqual(1);
  expect(invoke).toHaveBeenCalledWith("create_watchlist",expect.objectContaining({name:"My Items"}));
  expect(await screen.findByText("No items tracked for this league yet.")).toBeTruthy();
 });
});
