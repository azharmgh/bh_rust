use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use futures::StreamExt;

use crate::spiders::Spider;
use crate::processors::Processor;
use crate::Error;


enum SchedulerMsg {
    FoundUrls { source: String, urls: Vec<String> },
    ScraperDone,
}

enum ScraperMsg {
    Visit(String),
}

enum ProcessorMsg<T> {
    Process(T),
}



pub struct Crawler {
    delay: Duration, 
    crawling_concurrency: usize,
    processing_concurrency: usize,
}



impl Crawler {
     pub fn new(delay: Duration, crawling_concurrency: usize, processing_concurrency: usize) -> Self {
       Self {
          delay,
          crawling_concurrency,
          processing_concurrency,
        }
     }


     pub async fn run<S, P>(&self, spider: Arc<S>, processor: Arc<P>) -> Result<(), Error>
        where S: Spider + 'static,
              P: Processor<S::Item> + 'static
    {
        let (scheduler_tx, mut scheduler_rx) = mpsc::channel::<SchedulerMsg>(100);
        let (scraper_tx, scraper_rx) = mpsc::channel::<ScraperMsg>(self.crawling_concurrency * 400);
        let (processors_tx, processors_rx) = mpsc::channel::<ProcessorMsg<S::Item>>(self.processing_concurrency * 10);

        // 1. Seed the scheduler with start URLs                                                                                                         
        scheduler_tx.send(SchedulerMsg::FoundUrls {                                                                                                      
            source: "start".to_string(),
            urls: spider.start_urls(),                                                                                                                   
        }).await.map_err(|e| Error::ChannelSend(e.to_string()))?;

        // 2. Spawn the three actor tasks                                                                                                                
        let scheduler_handle = tokio::spawn(async move {                                                                                                 
                // Step 5 - scheduler actor                     
                let mut visited = HashSet::new();
                let mut active_scrapers: usize = 0;


                while let Some(msg) = scheduler_rx.recv().await {
                    match msg {
                        SchedulerMsg::FoundUrls { source: _ , urls } => {
                            for url in urls { 
                                if visited.insert(url.clone()) { 
                                    active_scrapers += 1;
                                    let _ = scraper_tx.send(ScraperMsg::Visit(url)).await;    
                                }
                            }
                        }
                        SchedulerMsg::ScraperDone => {
                            active_scrapers -= 1;
                            if active_scrapers == 0 {
                                break;
                            }   
                        }
                    }
                    
                } 
                
            });

          

       let scraper_handle = tokio::spawn(async move {
                // TODO: Step 6 - scraper workers (uses scraper_rx, processors_tx, scheduler_tx)
                drop(processors_tx);
                });

        let processor_handle = tokio::spawn(async move {
                // TODO: Step 7 - processor workers (uses processors_rx)
                drop(processors_rx);
                });  



        // 3. Wait for all three to finish                                                                                                               
        let _ = tokio::try_join!(scheduler_handle, scraper_handle, processor_handle);

        Ok(())
    }
}


