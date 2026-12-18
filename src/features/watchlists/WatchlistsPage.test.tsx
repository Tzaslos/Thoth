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

 it("expands a tracked item to show its collected source attributes",async()=>{
  const attributes={itemId:"item-1",itemName:"Dawn Edge",baseType:"Runic Blade",categoryId:"unique_weapons",leagueId:"Standard",variant:"Dusk",itemCategory:"weapon",corrupted:false,levelRequired:80,implicitModifiers:null,explicitModifiers:[{text:"Adds 4 to 9 damage"}],grantedSkillModifiers:null,propertyModifiers:null,requirementModifiers:null,utilityModifiers:null,sparkLine:null,limitedTo:null,radius:null,flavourText:"A quote",iconUrl:null,metadataAvailable:true,metadataStatus:"available",sourceId:"poe_ninja",sourceName:"poe.ninja public market API",observedAt:"2026-12-18T10:00:00Z",freshness:"available"};
  invoke.mockImplementation(async(command:string)=>{
   if(command==="list_watchlists")return [{watchlistId:"watch-1",name:"My Items",description:null,preferredCurrencyId:null,archivedAt:null,trackedItems:1,activeAlerts:0,unacknowledgedAlerts:0}];
   if(command==="get_watchlist_alert_events")return [];
   if(command==="get_watchlist_alert_rules")return [];
   if(command==="get_watchlist_entries")return [{entryId:"entry-1",watchlistId:"watch-1",itemId:"item-1",itemName:"Dawn Edge",leagueId:"Standard",categoryId:"unique_weapons",notes:null,targetPrice:null,targetCurrencyId:null,targetPercentage:null,addedAt:1,removedAt:null,enabled:true,valuation:null,attributes}];
   if(command==="get_watchlist_portfolio_summary")return {watchlistId:"watch-1",trackedItems:1,valuedItems:0,staleItems:0,unavailableItems:1,estimatedTotal:null,latestObservationAt:null,coveragePercent:0};
   return null;
  });
  render(<WatchlistsPage selectedLeague="Standard" initialItem={null} onConsumed={vi.fn()}/>);
  expect(await screen.findByText("Dawn Edge")).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:/Attributes/}));
  expect(await screen.findByText("Adds 4 to 9 damage")).toBeTruthy();
  expect(screen.getByText(/does not represent the random rolls/)).toBeTruthy();
 });
});
